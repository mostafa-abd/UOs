# Goals

What Universal OS has to do, how each goal is checked, and where its limit is. Nothing here has been measured yet. Results are published with the way they were measured, good or bad.

The smallest computer we build for has 2 GB of memory and no graphics card.

## Start in 5 seconds

**Target:** no more than 5 seconds from pressing the power button to a usable desktop.

**Check:** a stopwatch from power on, and `systemd-analyze` for the part that belongs to the system. Both numbers are published, on an SSD and on a hard disk.

**Limits**

- The computer's own firmware runs first, and no system can shorten it. On [one reported laptop](https://community.frame.work/t/improving-boot-times-on-the-framework-13-13-seconds-and-general-arch-setup-guide/79612) it took 4 to 6 seconds alone. On such a computer the target covers only what comes after the firmware.
- The target is meant for an SSD. An old hard disk will take longer.
- With an encrypted disk, the time to type the password comes on top. Newer computers with a TPM chip can unlock the disk by themselves.

Waking from sleep is the faster way back to work, so it gets the same attention as a full start.

## Use almost nothing

**Target:** the system itself stays small, so memory and processor time go to the apps.

**Check:** memory after the start, processor use while idle, and disk space, all on the 2 GB computer.

**Limit:** we promise no number before it is measured.

## Move in without losing anything

**Target:** someone who comes from another system keeps every file, and gets their apps back or a good replacement for each.

**Check:** test moves from real installations, comparing every file before and after.

**Limit:** files can be copied, but most installed programs cannot. They are installed again. [Moving from Windows](migration.md) explains how.

## Secure by default

**Target:** disk encryption, signed updates that can be undone, confined apps, and a private space for each Windows app.

**Check:** each protection has a test that tries to get past it.

**Limit:** a program that the user trusts with their files can still misuse them. The system can only limit how far it reaches.

## A look of your own

**Target:** colors, shades, transparency, icons and wallpaper change at once, without a restart.

**Check:** text stays readable at both ends of every slider, in light and dark.

**Limit:** glass costs processor time without a graphics card, so it can be turned off.

## A start-up screen worth seeing

**Target:** a U that opens into "Universal OS", with a thin progress bar below.

**Check:** the start takes the same time with and without it.

**Limit:** the bar follows the real start. If the computer is ready sooner, the animation is cut short.

## Apps from other systems

**Target:** apps run without an emulator or a virtual machine, so the resources in use are the app's own.

**Check:** each app in the Store is tested on real computers, and its rating says how it runs.

| Apps    | How they run                             | Limit                                                                                                                                   |
| ------- | ---------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| Linux   | Directly                                 | None                                                                                                                                    |
| Windows | Wine and Proton, on the same kernel      | Not every program works, and some games refuse to run because of anti-cheat                                                             |
| Android | Waydroid, a container on the same kernel | The container needs memory of its own. Apps made only for ARM processors need translation, which is slower                              |
| macOS   | Not supported                            | [Darling](https://phoronix.com/news/Darling-Old-macOS-Games-Linux) runs a few programs and is still experimental. We keep an eye on it  |
| iOS     | Not possible                             | [touchHLE](https://touchhle.org/faq.html), the closest project, runs only some games from about 2008 to 2011. Web versions fill the gap |

Whatever an app needs to run starts with it and stops when it closes.

### Other stores

The Universal OS Store brings the sources together. It cannot contain the stores of other companies:

- **Google Play** may only come preinstalled [under a license from Google](https://www.android.com/gms/), on [certified devices](https://support.google.com/googleplay/answer/7165974?hl=en). At most, users can add it themselves, and some apps will still refuse to run.
- **Microsoft Store** and its own package formats, MSIX and UWP, [do not work in Wine](https://www.theregister.com/2026/01/15/wine_11_arrives_faster_and/) today. Ordinary Windows programs do not need it: they come straight from their makers.
- **App Store**, for iPhone and Mac, works on Apple devices only.

## An office suite

**Target:** open, edit and save Word, Excel and PowerPoint files from the first day.

**Check:** a set of real documents, and memory use on the 2 GB computer. The choice waits for these results.

| Candidate                                                                                                                  | Notes                                                                                                            |
| -------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| LibreOffice                                                                                                                | The most established, with the widest set of programs                                                            |
| ONLYOFFICE                                                                                                                 | Close to the Microsoft Office layout                                                                             |
| [Euro-Office](https://help.nextcloud.com/t/euro-office-comes-to-your-desktop-with-the-nextcloud-office-desktop-app/252009) | Based on ONLYOFFICE. Released for the desktop in November 2026 as Nextcloud Office Desktop, with Debian packages |

**Limits**

- ONLYOFFICE and Euro-Office use the AGPLv3 license. We may change them, but our changes must stay open under that same license. The suite therefore remains a separate program with its own license, not a part of Universal OS.
- The makers of ONLYOFFICE [dispute the way Euro-Office uses their code](https://itsfoss.com/news/onlyoffice-forked/). This has to be clear before we ship it.

## One edition first

The general edition comes first and has to be good on its own. Editions for developers, streamers and gamers follow later. They add apps and settings to the same base, so nobody has to install the system again to change.
