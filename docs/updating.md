# Updating without downtime

On Linux, `/soulshale restart` (also `/soul restart`, the console and `restart.schedule`) keeps
the players connected (`restart.keep-players`, on by default): after the countdown the server
saves like `/stop`, then starts the server program again in the same process and hands it the
players' connections. The new server loads the world, and every player reloads it like after a
server switch behind a proxy: a short pause with a loading screen, no disconnect, and the
player comes back where it was with its inventory and state from the saved player data. In
the chat it reads "The server restarts now. You stay connected." before and "The server
restarted (1.2s)" after, with the time the restart took for it.

To update the server this way:

1. Put the new binary next to the running one as `<name>.new` (for example `soulshale.new` next
   to `soulshale`).
2. Run `/soulshale restart update` (with the countdown of `restart.countdown`),
   `/soulshale restart update <seconds> [<reason>]` or `/soulshale restart update 0` (at once).
   The server first runs the new binary (`<name>.new version`) and answers with its version
   and whether the players stay connected; if it does not run, nothing is scheduled and the
   answer says why. Without a reason the countdown names the new version.

A plain `/soulshale restart` also picks up a `<name>.new` that is there at the end of the
countdown. Replacing the binary with `mv` works too (copying over a running binary fails).
Each time, the new binary is checked again right before it is started: if it does not run, the
old one starts again.

What to know:

- The process stays the same: Docker, systemd and panels such as Pterodactyl see no exit, the
  console stays attached. In a container, the binary is the image's: a new image still needs a
  container restart (which disconnects the players).
- A new version that cannot take the players over (one with another handover format, which
  the answer of `restart update` names) is still started in the same process, but the players
  are disconnected with "The server is updating to a new version. Join again in a moment." and
  join again. Players of an older Minecraft version (`multiversion.versions`) stay connected if
  the new version still accepts their version; otherwise they are disconnected with the usual
  "Incompatible client" message.
- When the restart fails (the new program cannot be started, or the new server fails to start
  before it took the players over), the players are disconnected with "The server could not
  restart. Join again in a moment." instead of losing their connection without a word, and
  the process exits with `restart.exit-code` for a process manager to restart it.
- Plugins are disabled and loaded again exactly as in a normal restart; a plugin can still
  cancel the restart through its event. As in a normal stop, plugins see no quit events in the
  old server; in the new one every player joins again with the normal join events, without a
  join message in the chat. Every file and socket the old server or its plugins had open is
  closed, so plugin web servers and the like start again cleanly. With plugins of the Paper
  layer the players wait on the loading screen until the plugins are loaded.
- Bedrock players (`bedrock.enabled`) are sent back to the address they joined: their client
  reconnects by itself while the new server starts and shows a short connecting screen
  instead of a disconnect message. The Bedrock port stays open throughout, so the client's
  connection attempts wait for the new server. A client that gives up before the new server
  is up shows "Unable to connect" and joins again by hand.
- Behind Velocity (modern forwarding) the connection between the proxy and the server is kept
  like a player's connection: the proxy sees a configuration phase started by the server, as
  on a server switch. Other proxies must support that too (BungeeCord since 1.20.2).
- Players of an in-process client reconnect as after a normal restart. A changed
  `server-port` or `server-ip` (or Bedrock port) applies after a restart with
  `restart.keep-players=false`.
- The encryption state of the connections passes to the new program in memory only, within the
  same process; it never touches the disk or another process.
- On other systems (Windows, macOS), after a crash, or with `restart.keep-players=false`, the
  server exits with `restart.exit-code` (75) for a process manager to restart it, as before;
  the answer of `/soulshale restart` says that the players are disconnected and why.
  `restart update` needs Linux and `restart.keep-players`: elsewhere, replace the binary
  yourself and use `/soulshale restart`.
