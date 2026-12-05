# Security policy

## Supported versions

Only the latest release receives fixes.

## Reporting a vulnerability

Please **do not open a public issue** for a security problem. Use GitHub's private reporting instead: *Security* tab → *Report a vulnerability*. You should get an answer within a week.

Useful details: the LightGear version, Windows version, the devices connected, and the steps to reproduce.

## Scope

LightGear runs as the current user, without administrator rights, and makes no network connections. The areas where a bug could matter are:

- the commands written to the mouse and keyboard over HID;
- reading the settings file (`%APPDATA%\LightGear\config.txt`);
- the *Uninstall…* command, which deletes files and a registry value;
- the release executable itself (checked against the SHA-256 published with each release).

Problems with the vendors' own firmware or software are out of scope; please report those to Razer or Logitech.
