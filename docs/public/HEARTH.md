# Hearth: run your Lilith site on your own computer

Hearth is Lilith as a desktop app. It puts an icon in your tray, runs the Lilith server in the
background, and walks you through setup in your browser. Your site, its data and its keys stay
on your computer. Nothing is sent out to the internet unless you turn it on.

> Status: the tray, the setup wizard, folder backups, and update and roll back on disk are
> built and tested. The Windows installer and the Linux packages are not published yet. Until
> they are, nothing on this page can be downloaded.

## 1. Get it

On the downloads page, each file is listed with its size, its sha256 and a signature.

- **Windows:** `Lilith-Hearth-<version>-setup.exe`. It installs for you only, with no admin
  prompt, into `%LOCALAPPDATA%\Programs\Lilith`. A tick box (on by default) starts Lilith
  when you sign in.
- **Linux:** an AppImage (tray and server in one file), or a `.deb` that runs the server as a
  systemd **user** service. Neither needs root.

### Check your download before you run it

The checksum shows the file arrived complete. The signature shows it came from us.

Windows (PowerShell):

```powershell
Get-FileHash .\Lilith-Hearth-<version>-setup.exe -Algorithm SHA256
```

Linux:

```sh
sha256sum Lilith-Hearth-<version>.AppImage
```

The hash must match the line in `SHA256SUMS` on the downloads page. To check the signature as
well, follow "Per-file signatures" in [RELEASING.md](RELEASING.md). It uses the public key
printed on the downloads page.

### "Windows protected your PC"

The first Hearth release is not signed with a paid Windows certificate. Windows SmartScreen
will warn that it does not recognise the app. Check the file as shown above, then click
**More info** and then **Run anyway**. Some antivirus tools also flag new, unsigned apps. The
checksum and signature are the real check.

## 2. The tray

The flame icon shows how your site is doing:

- **Grey:** paused or stopped.
- **Amber:** starting, or not answering yet.
- **Green:** your site is running.

Menu:

- **Finish setup:** shown until you have created the owner key. Opens the wizard.
- **Open my site** and **Open admin:** open `http://localhost:<port>` in your browser. They
  work once the light is green. The port is picked on first run and kept after that, so your
  sign-in keeps working.
- **Update to <version>:** shown once updates are on and a newer version is ready (section 5).
- **Roll back to <version>:** shown after an update. It goes back to the version you had before.
- **Pause / Resume:** stops the server and starts it again. Your data is not touched.
- **Logs folder:** the server log (`lilithd.log`) and the tray's own log (`hearth.log`).
- **Quit:** stops the server and closes Lilith. No background process is left running.

If the server crashes, the tray starts it again. It waits 1 second at first and up to
30 seconds after repeated crashes.

## 3. The setup wizard

The first time Lilith starts, the wizard opens in your browser. It only accepts a one-time
code that the tray holds in memory, so nobody else on your network can open it. When you
finish, the wizard is gone.

0. **Checks.** Lilith checks for a free port, enough disk space, a data folder it can write
   to, and a correct clock. Anything wrong is explained in one sentence, with a way to fix it.
1. **What are you launching?** Website, Website + signups and mail, Shop, Community, Bookings,
   or Blank. Each choice lists the plugins it turns on. Then pick a site name and a look.
2. **Where will people reach it?** For now the only choice is **Only this computer**. It is
   free and nothing goes out to the internet. Home network, preview link, your own domain and
   moving to a real server are shown as "coming later".
3. **Make your owner key.** One button creates a passkey: Windows Hello, your phone or a
   security key. Write down the recovery codes before you continue. The key is tied to the
   address from step 2, so the address is chosen first.
4. **Turn things on.** Each plugin has a switch, a sentence on what it does, which outside
   services it may contact, and what it may cost. Spending limits start at $0.
5. **Your keys (optional).** You can add keys for outside services, such as a mail service,
   to the vault. Once saved, a key cannot be read back. Lilith shows only its fingerprint and
   last four characters.
6. **Backups.** Choose a folder (another disk, a USB stick, or a folder you already sync), a
   time of day and how many backups to keep. Click **Run one now** to test it.
7. **Done.** Shows your address, buttons for your admin and your site, and what keeps running
   in the background.

## 4. Backups

Backups are encrypted before they are written to your folder. Restoring one never overwrites
your live site: it writes a **new** database file and tells you where it is. Switching to it
is a separate step that you confirm with your passkey, and the old file is kept.

**Save your vault key.** Your stored keys are encrypted with a master key kept on this
computer. Export it from the admin and keep it somewhere safe. If you lose the computer and
did not save the vault key, your stored keys are lost too. Your pages and data can still be
restored from backups.

## 5. Updates and roll back

Updates are **off** in this release. They turn on in a later release, once our update
signing key ships. After that:

- Lilith checks our update server once a day. Updates come signed, and an update that does
  not match its signature is refused. You can turn checking off.
- Before an update, Lilith stops the server and copies your database to a **new** snapshot
  file. Then it starts the new version.
- Each version is kept in its own folder, `versions\<version>`. **Roll back** starts the
  version you had before. If the newer version changed your database, roll back puts the
  snapshot back as a new file. The newer database is renamed and kept, not deleted. The log
  lists every file involved.
- An older Lilith will not open a database that a newer one has changed. It stops and says
  why, so your data cannot be damaged. See [UPGRADE.md](UPGRADE.md).

## 6. What goes out to the internet

With **Only this computer** chosen and updates off, Lilith sends nothing out.

- The server listens on `127.0.0.1` only. No firewall rule or router change is made.
- Each outside service you turn on (mail, storage, update checks later) is listed in the admin
  with the addresses it may contact and its spending limit.
- Keys are entered only in the admin after you sign in with your passkey. They are never put
  in files, settings, logs or links.

## 7. Your PC is your server

Your site is online only while your computer is on, awake and running Lilith.

- **Sleep:** when the computer sleeps, your site stops answering. To keep it up, change your
  power settings. Lilith never changes them for you.
- **Restarts:** with "start when I sign in" ticked, Lilith comes back when you sign in.
- **Want it online all the time?** Move it to a real server. See [INSTALL.md](INSTALL.md)
  and `lilith deploy`.

## 8. Where things are

- **Windows app:** `%LOCALAPPDATA%\Programs\Lilith`
- **Your site and data:** the app's profile folder, in `site\`. The database, media, logs and
  backup staging are inside. Uninstalling Lilith keeps this folder.
- **Linux:** the same layout under `~/.local/share/lilith/`.
