# Accessing nym-vpnd on Linux

`nym-vpnd` lets root and members of the `nym-vpn` group connect without a password. Any other
user is asked to authenticate through polkit, which needs a polkit authentication agent running
in their session. Desktop environments usually ship one, but headless systems, SSH sessions and
minimal window managers often don't. Without an agent, `nym-vpnc` and the app can't connect.

The deb and AUR packages create the `nym-vpn` group. If you installed `nym-vpnd` some other way,
create the group first and restart the daemon, since it looks the group up at startup:

```sh
sudo groupadd --system nym-vpn
sudo systemctl restart nym-vpnd
```

To use `nym-vpnc` and the app without password prompts, add your user to the `nym-vpn` group:

```sh
sudo usermod -aG nym-vpn "$USER"
```

The daemon checks group membership on every connection, so this takes effect right away, with no
need to log out or restart the daemon.

Members of the group can control the VPN without authenticating, and so can any program running as
those users. Only add users you trust with that.

## Choosing how often to prompt

By default, polkit prompts on every connection to the daemon, so every `nym-vpnc` command asks for
a password. Use `nym-vpnc polkit set <mode>` to change that:

- `always` (default): prompt on every connection.
- `terminal-session`: prompt once for each terminal session, and again 5 minutes after the last
  password. Use `--timeout` to set a different number of minutes, or `--timeout never` to prompt
  only once until the terminal's shell exits.

Clients running outside of a terminal, such as the app, are prompted on every connection in both
modes.

`nym-vpnc polkit get` shows the current mode. The mode applies to all users of the device, so
changing it always asks for an administrator password, even if you've already authenticated or are
in the `nym-vpn` group. This needs a polkit authentication agent. The new mode takes effect right
away and is kept when the daemon restarts. Changing the mode or restarting the daemon makes everyone
authenticate again on their next connection.

In the `terminal-session` mode every tab, split or tmux pane is a session of its own. Until the
timeout, any program started from it can control the VPN without authenticating.
