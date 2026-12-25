# Emoji

`build.sh` makes the font with the emoji of Universal OS as a Debian package, `universal-os-emoji`. It takes the newest font Noto Color Emoji, which knows every emoji of Unicode 18, and puts other pictures into it. The name stays the same and the version is higher, so every app takes it by itself. Debian's font can stay beside it.

| `SET`     | Pictures                                                                                        | Font    |
| --------- | ----------------------------------------------------------------------------------------------- | ------- |
| `fluent`  | Fluent Emoji of Microsoft in 3D. What it does not have, and that is 556 of 3,963, is Noto in 3D | 16.9 MB |
| `noto-3d` | Noto Emoji of Google in 3D                                                                      | 19.7 MB |
| `noto`    | Noto Emoji as in Debian, but the newest ones                                                    | 10.7 MB |

The word `SET` at the top of `build.sh` chooses one. Whoever changes it also puts a higher number into `version` there. Flags are always the ones of Noto. A picture is 96 pixels high, enough for large letters on a sharp screen. With 72 the font has 12.8 MB, with 128 it has 22.6 MB.

```sh
sudo apt install git pngquant python3-fonttools python3-pil
./emoji/build.sh out
```

It gets about 190 MB of pictures from GitHub, each set at one fixed commit. With `CACHE=/folder` they stay for the next time.

Fluent Emoji is under the MIT License, Noto Emoji under the SIL Open Font License 1.1. Both texts are in the package.
