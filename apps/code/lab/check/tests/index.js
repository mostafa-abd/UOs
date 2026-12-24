// Runs inside the editor and asks it to do what people do all day. The answers go to $CHECK_OUT.
const fs = require('fs');
const path = require('path');
const vscode = require('vscode');

const root = vscode.workspace.workspaceFolders[0].uri.fsPath;
const results = {};
const save = () => fs.writeFileSync(process.env.CHECK_OUT, JSON.stringify(results, null, 1));
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const uri = (name) => vscode.Uri.file(path.join(root, name));

/** Asks again until there is an answer. Language servers need a while. */
async function until(ask, seconds = 90) {
  const end = Date.now() + seconds * 1000;
  let last;
  while (Date.now() < end) {
    try {
      const answer = await ask();
      if (answer) return answer;
    } catch (error) {
      last = error;
    }
    await wait(700);
  }
  throw last ?? new Error('no answer');
}

async function check(name, work, seconds = 150) {
  const began = Date.now();
  try {
    const timer = wait(seconds * 1000).then(() => Promise.reject(new Error('took too long')));
    const answer = await Promise.race([work(), timer]);
    results[name] = { ok: true, seconds: (Date.now() - began) / 1000, answer };
  } catch (error) {
    results[name] = {
      ok: false,
      seconds: (Date.now() - began) / 1000,
      error: String(error?.message ?? error).slice(0, 400),
    };
  }
  console.log(name, JSON.stringify(results[name]));
  save();
}

const place = (document, text, after = 0) =>
  document.positionAt(document.getText().indexOf(text) + after);

/** Definition in another file, completions, hover and the mistake that the file contains. */
async function language(name, file, { call, other, member, complete, mistake }) {
  await check(`${name}: open`, async () => {
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri(file)));
    return vscode.window.activeTextEditor.document.languageId;
  });
  const document = await vscode.workspace.openTextDocument(uri(file));
  await check(`${name}: definition`, () =>
    until(async () => {
      const found = await vscode.commands.executeCommand(
        'vscode.executeDefinitionProvider',
        document.uri,
        place(document, call, 1),
      );
      const target = found
        ?.map((one) => (one.targetUri ?? one.uri).fsPath)
        .find((one) => one.endsWith(other));
      return target && path.basename(target);
    }),
  );
  await check(`${name}: completions`, () =>
    until(async () => {
      const at = place(document, member, member.length);
      const list = await vscode.commands.executeCommand(
        'vscode.executeCompletionItemProvider',
        document.uri,
        at,
        '.',
      );
      const names = list?.items.map((item) => item.label.label ?? item.label) ?? [];
      return (
        names.some((one) => String(one).trim().startsWith(complete)) &&
        `${names.length} with ${complete}`
      );
    }),
  );
  await check(`${name}: hover`, () =>
    until(async () => {
      const found = await vscode.commands.executeCommand(
        'vscode.executeHoverProvider',
        document.uri,
        place(document, call, 1),
      );
      return (
        found?.length &&
        found[0].contents
          .map((one) => one.value ?? one)
          .join(' ')
          .slice(0, 120)
      );
    }),
  );
  await check(`${name}: mistakes`, () =>
    until(() => {
      const found = vscode.languages
        .getDiagnostics(document.uri)
        .find((one) => one.message.includes(mistake));
      return found && found.message.slice(0, 120);
    }),
  );
  await check(`${name}: rename`, () =>
    until(async () => {
      const edit = await vscode.commands.executeCommand(
        'vscode.executeDocumentRenameProvider',
        document.uri,
        place(document, call, 1),
        'renamed',
      );
      return edit?.size >= 2 && `${edit.size} files`;
    }, 30),
  );
}

/** Stops at a line, looks at a variable, goes on. */
async function debug(name, configuration, file, line) {
  await check(`${name}: debugging`, async () => {
    const spot = new vscode.SourceBreakpoint(
      new vscode.Location(uri(file), new vscode.Position(line - 1, 0)),
    );
    vscode.debug.addBreakpoints([spot]);
    let stopped;
    const tracker = vscode.debug.registerDebugAdapterTrackerFactory('*', {
      createDebugAdapterTracker: (session) => ({
        onDidSendMessage: (message) => {
          if (message.type === 'event' && message.event === 'stopped')
            stopped = { session, thread: message.body.threadId };
        },
      }),
    });
    try {
      const began = await vscode.debug.startDebugging(vscode.workspace.workspaceFolders[0], {
        name,
        request: 'launch',
        ...configuration,
      });
      if (!began) throw new Error('did not start');
      const { session, thread } = await until(() => stopped, 60);
      const { stackFrames } = await session.customRequest('stackTrace', {
        threadId: thread,
        startFrame: 0,
        levels: 1,
      });
      const answer = await session.customRequest('evaluate', {
        expression: 'total',
        frameId: stackFrames[0].id,
        context: 'watch',
      });
      await wait(1500);
      return `stopped at line ${stackFrames[0].line}, total = ${answer.result}`;
    } finally {
      await vscode.debug.stopDebugging();
      vscode.debug.removeBreakpoints([spot]);
      tracker.dispose();
      await wait(1000);
    }
  });
}

async function basics() {
  results.version = `${vscode.env.appName} ${vscode.version}`;
  results.extensions = vscode.extensions.all
    .filter((one) => !one.id.startsWith('vscode.'))
    .map((one) => `${one.id} ${one.packageJSON.version}`);
  save();
  await check('files: write and read Arabic', async () => {
    const document = await vscode.workspace.openTextDocument(uri('notes.txt'));
    const editor = await vscode.window.showTextDocument(document);
    await editor.edit((edit) => edit.insert(new vscode.Position(0, 0), 'مرحبا بالعالم\n'));
    await document.save();
    return (
      fs.readFileSync(path.join(root, 'notes.txt'), 'utf8').startsWith('مرحبا بالعالم\n') &&
      'the same'
    );
  });
  await check('terminal: runs a command', async () => {
    const terminal = vscode.window.createTerminal('check');
    terminal.show();
    terminal.sendText(`echo "$TERM_PROGRAM $(git --version)" > ${root}/terminal.txt`);
    return until(
      () =>
        fs.existsSync(path.join(root, 'terminal.txt')) &&
        fs.readFileSync(path.join(root, 'terminal.txt'), 'utf8').trim(),
      30,
    );
  });
  await check('tasks: run', async () => {
    const task = new vscode.Task(
      { type: 'shell' },
      vscode.TaskScope.Workspace,
      'make',
      'check',
      new vscode.ShellExecution(`echo done > ${root}/task.txt`),
    );
    await vscode.tasks.executeTask(task);
    return until(() => fs.existsSync(path.join(root, 'task.txt')) && 'ran', 30);
  });
  await check('git: status, stage, commit', async () => {
    const git = vscode.extensions.getExtension('vscode.git');
    const api = (await git.activate(), git.exports.getAPI(1));
    const repository = await until(() => api.repositories[0], 30);
    fs.appendFileSync(path.join(root, 'web/index.js'), '// one more line\n');
    await repository.status();
    const changed = await until(() => repository.state.workingTreeChanges.length, 20);
    await repository.add([path.join(root, 'web/index.js')]);
    await repository.commit('From the editor');
    const [last] = await repository.log({ maxEntries: 1 });
    return `${changed} changed, ${last.message.trim()}`;
  });
  await check('search: in all files', async () => {
    await vscode.commands.executeCommand('workbench.action.findInFiles', {
      query: 'addNumbers',
      triggerSearch: true,
    });
    return until(async () => {
      await vscode.commands.executeCommand('search.action.copyAll');
      const text = await vscode.env.clipboard.readText();
      return (
        text.includes('helper.js') &&
        `${text.split('\n').filter((line) => /^\s*\d+[,:]/.test(line)).length} lines`
      );
    }, 30);
  });
  await check(
    'look: follows the system',
    async () => `${vscode.window.activeColorTheme.kind} (1 light, 2 dark)`,
  );
}

exports.run = async () => {
  await basics();
  await language('JavaScript', 'web/index.js', {
    call: 'addNumbers(1, 2)',
    other: 'helper.js',
    member: '\nhelper.',
    complete: 'addNumbers',
    mistake: "not assignable to type 'number'",
  });
  await language('TypeScript', 'web/use.ts', {
    call: 'area(total',
    other: 'shape.ts',
    member: 'shape.',
    complete: 'area',
    mistake: "not assignable to type 'number'",
  });
  await debug(
    'JavaScript',
    { type: 'node', program: path.join(root, 'web/index.js'), cwd: root },
    'web/index.js',
    9,
  );
  if (process.env.CHECK_ONLY !== 'basics') {
    await language('Python', 'py/main.py', {
      call: 'add_numbers(',
      other: 'helper.py',
      member: 'helper.',
      complete: 'add_numbers',
      mistake: 'missing_name',
    });
    await debug(
      'Python',
      { type: 'debugpy', program: path.join(root, 'py/main.py'), cwd: root, justMyCode: true },
      'py/main.py',
      6,
    );
    await language('C++', 'cpp/main.cpp', {
      call: 'add_numbers(',
      other: process.env.CPP_OTHER ?? 'helper.hpp',
      member: 'helper::',
      complete: 'add_numbers',
      mistake: 'missing_name',
    });
    await debug(
      'C++',
      { type: 'lldb', program: path.join(root, 'cpp/good'), cwd: root },
      'cpp/good.cpp',
      5,
    );
    await language('Rust', 'rust/src/main.rs', {
      call: 'add_numbers(',
      other: 'helper.rs',
      member: 'helper::',
      complete: 'add_numbers',
      mistake: 'missing_name',
    });
  }
  await check('format: Prettier', async () => {
    const document = await vscode.workspace.openTextDocument(uri('web/ugly.js'));
    return until(async () => {
      const edits = await vscode.commands.executeCommand(
        'vscode.executeFormatDocumentProvider',
        document.uri,
        { tabSize: 2, insertSpaces: true },
      );
      return edits?.length && `${edits.length} edits`;
    }, 30);
  });
  results.end = true;
  save();
  await wait(1000);
};
