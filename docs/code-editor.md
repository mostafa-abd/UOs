# The code editor: RSCode

[RSCode](https://github.com/rokartur/rscode) is VS Code written anew in Rust, by people who are not connected with Microsoft. The uos Store offers it as the lighter choice for whoever looks for VS Code. VS Code and VSCodium stay in the Store too.

## What we change, and what not

The app is the **unchanged release** of its makers: one `.flatpak` file, checked by size and SHA-256 before it is installed. Nothing is built here. Its makers left out usage data, sign-in and assistants, and the Flatpak has no updater of its own, so nothing had to be taken out. New versions come with the catalogue of the Store.

Around it, the bridge ([`code_editor.rs`](../system/src/code_editor.rs)) does three things:

- **First settings.** [`apps/code/settings.json`](../apps/code/settings.json) goes to `~/.rscode/User/settings.json` when there is no such file. After that the file belongs to the user. It gives the window our frame with the red, yellow and green buttons, lets light and dark follow the system and uses the fonts of the system. The search row under the menu is off: together with our frame, this version pushes its status bar out of the window. The small map of the file is off and the cursor does not blink, because both cost time to draw on computers without a graphics card.
- **Open With.** The app itself only says that it opens folders. It is added for text and source code, behind the other apps, and never as the default.
- **Tools.** The app finds compilers that are installed as parts of Flatpak.

## Compilers and other tools

The terminal runs next to the app, in its sandbox. Git, C, C++, Python, CMake and GDB are there from the start. More comes from Flathub:

```sh
flatpak install --user flathub org.freedesktop.Sdk.Extension.node24//25.08
```

| For                | Name instead of `node24` | Download |
| ------------------ | ------------------------ | -------- |
| JavaScript         | `node24`                 | 30 MB    |
| Go                 | `golang`                 | 76 MB    |
| C and C++ (clangd) | `llvm21`                 | 126 MB   |
| Rust               | `rust-stable`            | 599 MB   |
| Java               | `openjdk21`              | 593 MB   |

They are found when the app is started again from the dock or the launcher. For a shell on the computer itself, outside the sandbox, run `flatpak-spawn --host bash` in the terminal of the editor.

The sandbox protects little here: like VS Code, the app may read all files of the user and start programs.

## Compared with VS Code

Flatpaks, each row on one virtual machine of GitHub, limited to 2 processor cores and 2 GB of memory, **without a graphics card**, Debian 13, labwc 0.8.3, the middle of three runs, December 2026. Memory is the proportional set size of all processes of the app.

|                                      | RSCode 1.151.0.5 | VS Code 1.151.1 | VSCodium 1.143 |
| ------------------------------------ | ---------------- | --------------- | -------------- |
| Memory, no project                   | 370 MB           | 612 MB          | 412 MB         |
| Memory, TanStack Query 5.90          | 578 MB           | 886 MB          | 684 MB         |
| Memory, Vue 3.5 (own TypeScript)     | 952 MB           | 965 MB          | 765 MB         |
| Text of the file visible after       | 1.6 s            | 2.9 s           | 2.6 s          |
| Extensions ready after               | 1.9 s            | 6.1 s           | 5.7 s          |
| Processor, waiting                   | 0.5 %            | 0.5 %           | 0.5 %          |
| Processor, holding the key Down      | 133 %            | 10 %            | 9 %            |
| Download of the app                  | 115 MB           | 271 MB          | 221 MB         |
| Download of its runtime, when needed | 0.9 GB           | 0.7 GB          | 0.7 GB         |

With a cursor that blinks, RSCode needs 6 % of the processor while it waits.

So it saves memory and starts faster, but not in every project: when a project asks for its own TypeScript, RSCode uses the slower service of VS Code. Without a graphics card it needs much more of the processor, because it draws everything with Vulkan. With a graphics card this has not been measured.

Tried in the Flatpak with extensions from Open VSX: definitions, completions, hints and mistakes in JavaScript, TypeScript, Python, C++ and Rust, debugging in JavaScript, Python and C++, Git, tasks, the terminal, formatting with Prettier.

## Arabic

Letters are joined and shaped well. Typing works, and the shortcuts work with the Arabic layout too. But a line whose first letter is Arabic is turned around as a whole: `//`, `#` and the space in front move to the other end, and when it is too long for the window its beginning lands in the second row. This is [known to its makers](https://github.com/rokartur/rscode/issues/910). The preview of Markdown reads well. For Arabic texts VSCodium is the better choice.

## License and name

- RSCode is under Apache-2.0, © 2026 Artur Rok. The parts from VS Code are under MIT, © Microsoft Corporation. `LICENSE.txt`, `NOTICE.txt` and `ThirdPartyNotices.txt` are inside the app.
- We pass on the unchanged file, so it keeps its name and its icon. Apache-2.0 gives no right to a name: a version that we change would have to say so, keep the notices, and have another name and icon.
- "Visual Studio Code" is a trademark of Microsoft. We only name it to compare.
- Extensions come from Open VSX. The marketplace of Microsoft, and some of its extensions such as C/C++, may only be used with its own products.

## A new version

```sh
node apps/code/new-version.mjs
```

It writes version, address, size and SHA-256 of the newest release into [`store-entry.json`](../apps/code/store-entry.json). Then install it, open a project, look at the window buttons, the terminal and Arabic text, correct "installed" and the limits, and make the catalogue anew.
