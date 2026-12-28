# Accessing nym-vpnd on Linux

`nym-vpnd` lets root and members of the `nym-vpn` group connect without a password. Any other
user is asked to authenticate through polkit, which needs a polkit authentication agent running
in their session. Desktop environments usually ship one, but headless systems, SSH sessions and
minimal window managers often don't. Without an agent, `nym-vpnc`, `nym-exclude` and the app can't
connect.

The deb and AUR packages create the `nym-vpn` group. If you installed `nym-vpnd` some other way,
create the group first and restart the daemon, since it looks the group up at startup:

```sh
sudo groupadd --system nym-vpn
sudo systemctl restart nym-vpnd
```

To use `nym-vpnc`, `nym-exclude` and the app without password prompts, add your user to the `nym-vpn` group:

```sh
sudo usermod -aG nym-vpn "$USER"
```

The daemon checks group membership on every connection, so this takes effect right away, with no
need to log out or restart the daemon.

Members of the group can control the VPN without authenticating, and so can any program running as
those users. Only add users you trust with that.
