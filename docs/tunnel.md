# Play with friends without port forwarding

A server at home (a Raspberry Pi, a PC behind a router) is usually not reachable from the
internet: the router would need a port forwarding, and some connections (mobile internet,
shared addresses of the provider) cannot get one at all. The tunnel makes the server reachable
without any router setup: the server connects **outward** to a relay, and friends join the
address the relay gives it.

```
friend ──▶ relay (<name>.tunnel.soulshale.org) ◀── your server at home
```

## Turn it on

In game (operator, level 4) or in the console:

```
/soulshale tunnel on
```

After a moment `/soulshale tunnel` shows the address, for example
`k3vq7zx2ma.tunnel.soulshale.org`. Click it to copy it, and give it to your friends: they add
it as a server address in Minecraft, like any other server. The address stays the same across
restarts.

| Command | What |
|---|---|
| `/soulshale tunnel` (`status`) | Whether the tunnel is on, the address (a click copies it), the relay, and why it waits or was refused. |
| `/soulshale tunnel on` | Connects to the relay; also after every restart until it is turned off. |
| `/soulshale tunnel off` | Disconnects. Players who joined through the tunnel are disconnected. |
| `/soulshale tunnel name <name>` | An own name: friends join `<name>.tunnel.soulshale.org`. 3 to 32 characters, `a-z`, `0-9` and `-`. The name belongs to your server as long as it comes online now and then; if another server has it, the status says so. `/soulshale tunnel name` alone goes back to the name the relay gave. |

The commands change `tunnel.enabled` and `tunnel.name` in `soulshale.toml`; `/soulshale config`
shows them as well.

## How it works and what it costs

- Off (the default), nothing runs.
- On, the server keeps one encrypted connection to the relay. For every player who joins, the
  server opens one more connection to the relay; the relay passes the player's traffic through
  unchanged. Minecraft encrypts it itself (online mode), so the relay cannot read it.
- The server sees each player's real address: bans by IP, the whitelist, rate limits and logs
  work as usual. It trusts that address only on connections it opened itself to the relay of
  its configuration.
- The server proves who it is with a key it creates on the first start of the tunnel:
  `tunnel.key` in the server folder. **Keep it with the server** (it is in backups of the
  folder): with the key, the address stays; a new key gets a new address. Do not share it.
- The relay limits players, bandwidth and new connections per server, so that it stays fair for
  everybody. When the relay is full, the server tries again by itself.

The default relay is the default public relay of the Soulshale project. Players on a server
that is also reachable directly (port forwarding, a hosting provider) do not need the tunnel.

## Your own relay

You can run the relay yourself, for example on a small rented server, and point your servers to
it in `soulshale.toml`:

```toml
[tunnel]
enabled = true
relay = "tunnel.example.org:25580"
# only when the relay uses a self-signed certificate: its SHA-256 fingerprint
relay-fingerprint = ""
```

How to set up a relay (DNS, ports, certificate, limits) is described in the
[soulshale-relay](https://github.com/hthoene/soulshale-relay) project.
