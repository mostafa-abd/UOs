# The interface as an app

The app fills the screen, without tabs or an address bar, and all shortcuts go to the shell. It needs Node.js 22.12 or newer, and about 700 MB of disk space for Electron and the finished app.

```sh
npm --prefix desktop ci
npm run app
```

`npm run app:package` puts the finished app in `dist/app`. To leave it, choose **Shut Down…** in the system menu or press `Alt` `F4`.

Everything about the computer is a demo with sample data here: installs, files, Wi-Fi, battery, weather, music and the web browser. Settings, notes and reminders are saved in the app only.

There, `Alt` `Tab` and the Windows key go to the shell while it is in front. A switch in **System Settings › Keyboard** gives them back to Windows.
