# Running every app

The aim is one system for apps from Linux, Windows, Android, iPhone and Mac. No single technique can do that, so the Store tries several, one after the other, and picks the first that works for the app and the computer.

> **Status:** this is the plan. None of it has been built or tested on Universal OS yet.

## The five ways

| Way                              | What happens                                                                               | What it costs                                                 |
| -------------------------------- | ------------------------------------------------------------------------------------------ | ------------------------------------------------------------- |
| 1. **Directly**                  | The app has a Linux version                                                                | Only the app itself                                           |
| 2. **Through a translation**     | Wine and Proton for Windows, Waydroid for Android. Same kernel, no emulator                | A little more memory, only while an app is open               |
| 3. **From a device you own**     | The app runs on your phone or Mac. Its window, mouse and keyboard are on the computer      | A video stream. The device has to be nearby and turned on     |
| 4. **On the web**                | The official web version opens in a window of its own                                      | A browser page                                                |
| 5. **In a real copy of Windows** | A virtual machine starts for one app and stops after it. Optional, never set up by default | At least 4 GB of memory for Windows, 32 GB of disk, a license |

The first four need no emulator and no virtual machine. The fifth is the last resort, for a strong computer and a program that has no other way. The numbers for it come from [WinBoat](https://github.com/winboat-org/winboat), a project that already works this way.

## What this gives each system

| Apps    | First choice             | When that fails                                                       | What stays out of reach                                                   |
| ------- | ------------------------ | --------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| Linux   | Directly                 |                                                                       |                                                                           |
| Windows | Linux version, then Wine | Web, then a real copy of Windows                                      | Games whose anti-cheat refuses both Wine and virtual machines             |
| Android | Waydroid                 | Your Android phone, which also has Google Play                        | Apps that block screen sharing, such as most banking apps                 |
| iPhone  | Your iPhone, or the web  |                                                                       | Apps without a web version, for people without an iPhone. Protected video |
| Mac     | Linux or Windows version | Your Mac, or [Darling](https://www.darlinghq.org) for the few it runs | Mac-only apps, for people without a Mac                                   |

### Android phone

[scrcpy](https://github.com/Genymobile/scrcpy) opens an app from the phone on a [screen of its own](https://sources.debian.org/src/scrcpy/3.3.4-1/doc/virtual_display.md), so the app gets a normal window while the phone stays free. It is open source and part of Debian. The app runs on a certified phone with its own Google Play.

Apps that forbid screenshots, such as most banking apps, [stay black](https://github.com/Genymobile/scrcpy/issues/36) on the computer. For those, the way is the bank's website.

### iPhone

The iPhone sends its screen over AirPlay, and the computer acts as a Bluetooth mouse and keyboard. Nothing is installed on the phone. [Several](https://github.com/jdlorentzen/iPhone_on_Linux) [projects](https://github.com/0x0elliot/phoneuse) do this on Linux today. Apple does not support it, an iOS update can break it, and it shows the whole screen, one app at a time.

### Mac

macOS has screen sharing built in, and a Linux computer can connect to it. Apple's license allows macOS on Apple computers only, so we never run macOS itself.

## Stores

| Store           | What we do                                                                                                                                                                                                                                                                                                                                      |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Google Play     | One button in the Store adds it to the Android container, through [Waydroid's own steps](https://docs.waydro.id/faq/google-play-certification). It cannot come preinstalled without a [license from Google](https://www.android.com/gms/), which Google gives to makers of certified devices. We can apply when there is a company and a device |
| Microsoft Store | Our Store reads the [public list behind Microsoft's winget](https://github.com/microsoft/winget-pkgs), which names the maker's own download and its checksum, and installs it through Wine. Apps that exist only in the Microsoft Store need way 5                                                                                              |
| App Store       | Stays on the iPhone or Mac, and its apps come through way 3                                                                                                                                                                                                                                                                                     |

## Bringing installed programs along

The person chooses for each program. [Moving from Windows](migration.md) describes the rest of the journey.

1. **Same program, with its settings.** The Linux version is installed and the old settings folder is copied into place, so it opens the way it was left.
2. **Games without a second download.** The files of Steam games are copied, then Steam checks them and downloads only what differs.
3. **Try it as it is.** The program's folder, its settings and its registry keys are copied into a private Wine space. This works for simple programs. It fails for programs with drivers, services or strict activation, and then the maker's installer is used instead.

## What nobody can promise

- An app that is made to refuse other systems will refuse. This is true for some games, and for apps that check the device.
- An iPhone app needs an iPhone, and a Mac-only app needs a Mac.
- Ways 2, 3 and 5 depend on other people's work, and an update can break an app until it is fixed.

So the Store never says that everything works. It says which way it will use, what that needs, and how well it was tested.
