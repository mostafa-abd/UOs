# Phones and other computers

The app Phone links phones, tablets and computers with this one. Nothing goes over the internet, and no account is needed.

## Ways to connect

| Way                    | The other device needs           | What works                                                                                               | Code                              |
| ---------------------- | -------------------------------- | -------------------------------------------------------------------------------------------------------- | --------------------------------- |
| Wi-Fi or cable network | KDE Connect, free                | Android: files, messages, notifications, clipboard, music, find. iPhone: files, clipboard, battery, find | `link`, `hub`, `talk`, `transfer` |
| Bluetooth              | Nothing                          | Calls, contacts, messages, files with Android                                                            | `bluetooth`, `calls`, `texts`     |
| Nearby                 | LocalSend, free, or Universal OS | Files, without linking                                                                                   | `nearby`                          |
| Link for any device    | A browser                        | Files in both directions, for one device and ten minutes                                                 | `page`                            |
| USB                    | Nothing                          | Pictures and files in Files. Android has to allow it on its screen                                       | `places`                          |
| Hotspot                | Nothing                          | Joins this computer like a Wi-Fi, where there is no other one                                            | `hotspot`                         |

## What phones do not allow

- **iPhone, messages:** only new ones, from one person at a time, and only while it is connected over Bluetooth. Older messages, groups and pictures stay on the phone. "Show Notifications" has to be on for this computer in its Bluetooth settings.
- **iPhone, files over Bluetooth:** Apple does not allow it. KDE Connect or LocalSend do it over Wi-Fi, while their app is open.
- **iPhone, notifications of other apps:** not there yet.
- **iPhone over USB:** only pictures and films, and only for reading.
- **Android, calls:** they can only be taken here over Bluetooth. Over Wi-Fi this computer only shows who is calling.

## Safety

- A new device needs a yes on both sides, and both show the same code. Every ability can be turned off for each device.
- Devices are only looked for, and let in, in networks that the user called their own. Everywhere else the computer stays silent.
- Files of a device that is not linked are only taken after a question. Files of a linked one over Wi-Fi come in by themselves, over Bluetooth they are asked for.
- Linked devices talk over TLS, and the certificate of each one is remembered. The page for any device is not encrypted, because browsers would warn about it. Its address holds a secret, and it belongs to the first device that opens it.
- The process that talks to devices is confined with Landlock to `~/.config/universal-os/phone`. The bridge itself carries files between that folder and those of the user.
- The firewall is closed. `universal-os-doors` opens only doors with a name (`link`, `nearby`, `page`, `hotspot`), only for private addresses on one network device, and only for two minutes. While something is in use the bridge asks again.
- The process ends by itself when no device is linked, nothing is shared and the app is closed.

## Tests

`.github/workflows/phone.yml` links with the real KDE Connect in a network of its own, and with a pretend phone (`tests/phone/pretend_phone.py`) that answers in place of BlueZ, obexd and PipeWire. It also tries the firewall from outside. What a real radio does can only be seen with a real phone.
