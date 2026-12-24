# The code editor: RSCode and Universal Code

[RSCode](https://github.com/rokartur/rscode) is VS Code written anew in Rust, by people who are not connected with Microsoft. **Universal Code** is our changed build of it. It puts right what kept RSCode from taking the place of VS Code here: lines that begin with Arabic, the work without a graphics card, and what was missing for JavaScript and TypeScript.

Until Universal Code has a release, the uos Store offers the unchanged RSCode of its makers as the lighter choice for whoever looks for VS Code ([`store-entry.json`](../apps/code/store-entry.json)). VS Code and VSCodium stay in the Store too.

## What we change

Each change is one file in [`apps/code/patches`](../apps/code/patches), for one exact commit of RSCode. Its first lines say what it does, why, and where it comes from. The files bring their own tests.

| Patch                  | What it does                                                                                           |
| ---------------------- | ------------------------------------------------------------------------------------------------------ |
| `vendored-renderer`    | Takes the part that draws into the source, unchanged, so that it can be changed                        |
| `left-to-right-base`   | Lines of code and labels keep their direction when they begin with Arabic                              |
| `bidi-lines`           | Order, wrapping, cursor, clicks, selection and search hits in lines with Arabic, as in VS Code         |
| `product-name`         | Name, data folder and first settings come from one file                                                |
| `flatpak-settings`     | Takes over settings, keys, snippets and extensions of VS Code and VSCodium from Flathub                |
| `processor-renderer`   | Without a graphics card the processor draws, and only the parts of the window that have changed        |
| `rows-above-the-parts` | The status bar stays in the window when it has our frame and the search row                            |
| `light-typescript`     | More projects stay on the light service, and Rename finds the uses in other files of CommonJS projects |
| `less-to-draw`         | A key draws the editor, not the whole window                                                           |

With a graphics card, drawing goes the same way as in RSCode.

## How it is built

```sh
node apps/code/build/prepare.mjs <empty folder>          # RSCode at our commit, the patches, the name, the notices
apps/code/build/tree.sh <folder>                         # the parts of VS Code around the program
cargo build --release -p app --locked                    # in <folder>/native
apps/code/build/flatpak.sh <folder> <folder for the result>
```

The workflow [Code editor](../.github/workflows/code-editor.yml) does this on GitHub and keeps the Flatpak as a file of the run. It also runs the tests of RSCode with ours among them. The Flatpak is packed by the scripts of RSCode. The commits of the sources and the hashes of the extensions that come with it are in [`product.json`](../apps/code/product.json).

**Name and icon** are in one place: `product.json` (name, id, command, data folder) and `icon.svg` in [`apps/code`](../apps/code). `node apps/code/build/icon.mjs` draws the icon anew. When the id changes, `EDITORS` in the bridge has to follow; a test says so.

To change a patch: `node apps/code/build/patches.mjs <folder>` writes the commits of the folder back as patches, each commit that ends in `Patch: <name>`.

## Settings

Our first settings are in [`apps/code/settings.json`](../apps/code/settings.json): the frame of the system with the red, yellow and green buttons, light and dark with the system, the fonts of the system, no usage data, no search for updates. In Universal Code they are the defaults, so there is no settings file until the user changes something; `settings` in `product.json` holds what differs there. On its first start it copies the settings of an installed RSCode once, or offers to import those of VS Code.

For RSCode the bridge ([`code_editor.rs`](../system/src/code_editor.rs)) writes them to `~/.rscode/User/settings.json` when there is no such file. For both editors it also does two things:

- **Open With.** The apps only say that they open folders. They are added for text and source code, behind the other apps, and never as the default.
- **Tools.** They find compilers that are installed as parts of Flatpak.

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

- RSCode is under Apache-2.0, © 2026 Artur Rok. The parts from VS Code are under MIT, © Microsoft Corporation. The part that draws is from gpui-fast by Longbridge, under Apache-2.0. `LICENSE.txt`, `NOTICE.txt` and `ThirdPartyNotices.txt` are inside the app.
- Our changes are under Apache-2.0 too. As section 4 of the license asks, each changed file says in its first line that it was changed, and `NOTICE.txt` lists the changes.
- The license gives no right to the name RSCode. So the changed build has its own name, icon, id and data folder, and only says that it is based on RSCode.
- "Visual Studio Code" is a trademark of Microsoft. We only name it to compare.
- Extensions come from Open VSX. The marketplace of Microsoft, and some of its extensions such as C/C++, may only be used with its own products.

## A new version

- **Universal Code:** write the new commit of RSCode into `product.json`, make the folder anew and repair the patches that no longer fit. Push to a branch `work/code-…`: the workflow builds and tests. Try the Flatpak, raise `release`, put it into a release, and write address, SHA-256 and size into [`store-entry.next.json`](../apps/code/store-entry.next.json), which then becomes `store-entry.json`.
- **RSCode:** `node apps/code/new-version.mjs` writes version, address, size and SHA-256 of its newest release into `store-entry.json`. Install it, open a project, look at the window buttons and the terminal, and correct "installed" and the limits.

Then make the catalogue anew.
