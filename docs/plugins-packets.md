# Packets

[Plugin development](plugins.md) › Packets

## Listeners

```rust
let id = network::packet_id(packet_state::PLAY, true, "minecraft:set_title_text")?;
network::listen(true, packet_state::PLAY, id).handle(|packet| {
    packet.cancel();
    Ok(())
})?;
```

- A listener sees one packet id (or every id with `packet_id::ANY`) in one direction and
  connection state. Bodies are raw: the id as a `VarInt`, then the fields, in the server's
  protocol version; clients of older versions are translated behind the listeners.
- `cancel()` drops a packet, `set_body` replaces it, `insert(after, body)` sends another packet
  to the same connection before or after it.
- `broadcast()` receives a packet sent to many players once, before it is encoded per player.
- Listeners run on the network threads, in order per connection and direction, without the
  plugin's state. Keep them short.
- With the SDK feature `packets`, `soulshale_plugin::protocol` decodes and encodes the typed
  packets of the Minecraft version the plugin is built for.

`network::send` sends a packet to a player, `network::receive` handles one as if the player had
sent it; `Player::plugin_message` sends on a plugin channel (`load.channel("ns:name")` registers
one players may send on).

## Anti-cheat checks

Anti-cheat plugins ask the server instead of rebuilding its physics; none of this costs anything
while no plugin uses it.

- **Movement**: `event::PlayerMove` per movement packet (cancel to set the player back) or
  `event::PlayersMoved` once per world and tick. `ctx.player(uuid).state()` gives the server's
  view: position, box, velocity, ground, sprinting, sneaking, flying, attack strength, the
  last input keys, an unconfirmed teleport.
- **Collisions**: `raw::worlds::collision_boxes`, `box_check` and `collide_move` use the server's
  own collision code (blocks, world border, stepping up).
- **Reach and sight**: `ctx.world(world).raytrace(..)`.
- **Client**: `Player::client` tells Java or Bedrock, the protocol and game version the client
  really speaks, its brand and, for Bedrock, the input mode.
- **Transactions**: a transaction is a ping the client answers once it has handled every packet
  before it. `network::on_transaction` receives the answers with their round trip;
  `network::send_transaction(player)` sends one, and in a listener `packet.transaction(after)`
  puts one right before or after a packet (e.g. around the knockback a player gets).

The example `anticheat` shows a speed check.
