# Proxy

`soulshale-proxy` is a Velocity-compatible proxy in front of Soulshale and Paper servers. Its
settings live in `proxy.toml`, which the proxy writes with comments for every key on its first
start. This page describes the settings that need more than a comment.

## Servers

Each backend is a name and an address:

```toml
[servers]
lobby = "127.0.0.1:25565"
```

A server may also be a table, which is needed for the settings below:

```toml
[servers.survival]
address = "127.0.0.1:25566"
```

## Starting servers on demand

The proxy can start a server only when a player joins it or switches to it, and stop it again
when it has been empty for a while. This saves the memory and CPU of servers nobody plays on.
Soulshale starts in well under a second with an existing world, so players barely notice;
Paper and other servers work the same way and just take longer to start.

It is off unless a server has an `on-demand` table. Servers without one are not affected at all.

```toml
[servers.survival]
address = "127.0.0.1:25566"

[servers.survival.on-demand]
# How the server is started (exactly one of command, docker or http, see below).
start = { command = "./soulshale", dir = "/srv/survival", output = "/srv/survival/console.log" }
# How it is stopped. Without stop, the proxy starts the server but never stops it.
stop = { input = "stop" }
# Seconds without players before the server is stopped (0 = never). Default 300 with stop.
stop-after-idle = 300
# Seconds the server has to answer after its start (1-600). Default 60.
start-timeout = 60
# Seconds the server has to stop answering after its stop (1-600). Default 60.
stop-timeout = 60
# Chat line for players who switch to the server while it starts; {server} is its name and
# & colour codes work. Empty = no message. Default "&7Starting {server}, please wait...".
starting-message = "&7Starting {server}, please wait..."
# Server list text while the server is stopped, if it is the first server of the player's try
# order or forced host. Empty = the proxy's motd. Default empty.
offline-motd = "&7Sleeping - join to wake it up"
```

What happens:

- **Join or switch to a stopped server.** The proxy pings the server first; one that already
  runs (started by hand, or before a proxy restart) is simply used. Otherwise the proxy runs
  `start` and pings the server until it answers, then connects the player as usual. A player
  who joins waits on the joining screen (the proxy keeps the connection alive); a player who
  switches with `/server` keeps playing on the old server and sees `starting-message`.
- **Several players at once.** All of them wait for the same start; the server is started once.
- **Timeout or failed start.** If the server does not answer within `start-timeout`, or the
  start command fails, the player goes to the next server of the try order like after any
  failed connection, or is disconnected with the reason when there is none.
- **Server list.** A stopped server is never started (nor asked) for the server list: the proxy
  answers itself, with `offline-motd` as text if it is set.
- **Idle stop.** Once nobody has been on the server for `stop-after-idle` seconds, the proxy runs
  `stop` and waits until the server no longer answers. If it still answers after
  `stop-timeout`, it is taken as running again. A player who joins while it stops waits for the
  stop to finish, then the server is started again.
- **Server gone.** If the process a `command` start launched ends, or the server cannot be
  reached any more, the next join starts it again.

### Start and stop methods

`start` and `stop` each take exactly one of these:

| Method | Example | What it does |
|---|---|---|
| `command` | `{ command = "./start.sh", dir = "/srv/survival", output = "console.log" }` | Runs the command through the shell (`sh -c`, on Windows `cmd /C`) in `dir` (default: the proxy's folder). It may be the server itself, which then runs as a child of the proxy, or a script that launches it (`systemctl start ...`) and returns. The command's output is appended to `output`, or discarded without it. The variable `SOULSHALE_PROXY_SERVER` holds the server's name, so one script can serve several servers. A start command that ends with an error before the server answers fails the start. |
| `input` | `{ input = "stop" }` | Stop only, with a `command` start: writes the line to the console (standard input) of the process the start launched. `stop` works for Soulshale, Paper and Vanilla. |
| `docker` | `{ docker = "survival", socket = "/var/run/docker.sock" }` | Starts or stops the container with this name or id through the Docker Engine API on its Unix socket (default `/var/run/docker.sock`). The proxy needs access to the socket. Docker gives a container 60 s to stop before it kills it. |
| `http` | `{ http = "https://panel.example.com/api/client/servers/1a2b3c4d/power", method = "POST", body = "{\"signal\":\"start\"}", token-env = "PANEL_TOKEN" }` | Sends a request (`method` GET, POST or PUT, default POST) with the optional JSON `body`. With `token-env`, the token in that environment variable is sent as `Authorization: Bearer <token>`; the token itself never goes into `proxy.toml`. Any 2xx answer is success. |

The `http` example matches the power API of Pterodactyl-style hosting panels: use the same URL
with `body = "{\"signal\":\"stop\"}"` as `stop`.

Backends started on demand still need the forwarding secret like every other backend. The
settings apply on `proxy reload`; a server that is starting or stopping finishes that first.
