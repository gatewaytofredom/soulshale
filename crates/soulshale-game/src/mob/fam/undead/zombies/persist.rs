//! Synched data and NBT of the zombie family.

use super::{set_can_break_doors, zs, zs_mut};
use crate::mob::common;
use crate::mob::{Kind, MobData};
use crate::player::encode::{DataWriter, serializer};
use soulshale_nbt::{Compound, Tag};

pub fn encode_data(w: &mut DataWriter<'_>, m: &MobData) {
    if m.kind == Kind::Giant {
        return;
    }
    let z = zs(m);
    w.boolean(16, m.baby, false);
    w.int(17, 0, 0);
    w.boolean(18, z.is_some_and(|z| z.converting), false);
    if m.kind == Kind::ZombieVillager {
        let z = z.cloned().unwrap_or_default();
        w.boolean(19, z.curing, false);
        w.raw(20, serializer::VILLAGER_DATA, false, |o| {
            soulshale_protocol::codec::write_varint(o, i32::from(z.villager_type));
            soulshale_protocol::codec::write_varint(o, i32::from(z.profession));
            soulshale_protocol::codec::write_varint(o, z.villager_level.max(1));
        });
        w.boolean(21, z.data_finalized, false);
    }
}

/// The conversion data of a zombie (`DrownedConversionTime`, `InWaterTime`).
pub fn save_conversion(m: &MobData, out: &mut Compound) {
    let z = zs(m).cloned().unwrap_or_default();
    out.insert(
        "DrownedConversionTime",
        if z.converting { z.conversion_time } else { -1 },
    );
    out.insert(
        "InWaterTime",
        if m.fluids.eye_in_water {
            z.in_water_time
        } else {
            -1
        },
    );
}

/// Reads the conversion data of a zombie.
pub fn load_conversion(m: &mut MobData, tag: &Compound) {
    let int = |k: &str| crate::mob::entity_nbt::get_int(tag, k);
    let z = zs_mut(m);
    z.in_water_time = int("InWaterTime").unwrap_or(0);
    match int("DrownedConversionTime") {
        Some(t) if t != -1 => {
            z.conversion_time = t;
            z.converting = true;
        }
        _ => z.converting = false,
    }
}

pub fn save(m: &MobData, out: &mut Compound) {
    if m.kind == Kind::Giant {
        return;
    }
    out.insert("IsBaby", m.baby);
    out.insert("CanBreakDoors", m.can_break_doors);
    save_conversion(m, out);
    save_attributes(m, out);
    let z = zs(m).cloned().unwrap_or_default();
    match m.kind {
        Kind::ZombieVillager => {
            let mut data = Compound::new();
            let name = |r: &soulshale_data::registry::Registry, i: u16| {
                r.entries
                    .get(usize::from(i))
                    .copied()
                    .unwrap_or("minecraft:none")
            };
            data.insert(
                "type",
                name(&soulshale_data::registry::VILLAGER_TYPE, z.villager_type),
            );
            data.insert(
                "profession",
                name(&soulshale_data::registry::VILLAGER_PROFESSION, z.profession),
            );
            data.insert("level", z.villager_level.max(1));
            out.insert("VillagerData", data);
            out.insert("VillagerDataFinalized", z.data_finalized);
            out.insert("ConversionTime", if z.curing { z.cure_time } else { -1 });
            if let Some(u) = z.cure_starter {
                out.insert("ConversionPlayer", uuid_ints(u));
            }
            out.insert("Xp", z.villager_xp);
            if let Some(g) = &z.gossips {
                out.insert("Gossips", g.save());
            }
            if let Some(o) = &z.offers {
                crate::mob::fam::village::merchant::save_offers(o, out);
            }
        }
        Kind::ZombifiedPiglin => common::save_anger(m, out),
        _ => {}
    }
}

/// `LivingEntity.addAdditionalSaveData`'s `attributes` of the zombies: the spawn bonuses of
/// `handleAttributes` (leader health and reinforcements, follow range, knockback resistance)
/// as the values they make, without effect modifiers.
pub fn save_attributes(m: &MobData, out: &mut Compound) {
    let a = m.base_attrs.as_deref().unwrap_or(&m.attrs);
    let entries = [
        ("minecraft:follow_range", a.follow_range),
        ("minecraft:knockback_resistance", a.knockback_resistance),
        ("minecraft:max_health", a.max_health),
        (
            "minecraft:spawn_reinforcements",
            zs(m).map_or(0.0, |z| z.reinforcement),
        ),
    ];
    let list = entries
        .iter()
        .map(|&(id, base)| {
            let mut c = Compound::new();
            c.insert("id", id);
            c.insert("base", base);
            Tag::Compound(c)
        })
        .collect();
    out.insert("attributes", soulshale_nbt::List(list));
}

/// The value of a saved attribute: its base with the modifiers applied (`AttributeInstance`
/// order: add, multiply base, multiply total).
fn attribute_value(c: &Compound) -> Option<f64> {
    let base = crate::mob::entity_nbt::get_double(c, "base")?;
    let mut mods = Vec::new();
    if let Some(Tag::List(l)) = c.get("modifiers") {
        for t in &l.0 {
            if let Tag::Compound(m) = t
                && let Some(amount) = crate::mob::entity_nbt::get_double(m, "amount")
            {
                mods.push((
                    m.get("operation").and_then(Tag::as_str).unwrap_or(""),
                    amount,
                ));
            }
        }
    }
    let mut v = base;
    for (op, a) in &mods {
        if *op == "add_value" {
            v += a;
        }
    }
    let mut r = v;
    for (op, a) in &mods {
        if *op == "add_multiplied_base" {
            r += v * a;
        }
    }
    for (op, a) in &mods {
        if *op == "add_multiplied_total" {
            r *= 1.0 + a;
        }
    }
    Some(r)
}

/// Reads the zombie attributes [`save_attributes`] writes (before the health, like
/// `LivingEntity.readAdditionalSaveData`): the shared attributes, and the reinforcement
/// chance, which only zombies keep.
pub fn load_attributes(m: &mut MobData, tag: &Compound) {
    crate::mob::entity_nbt::load_attributes(m, tag.get("attributes"));
    let Some(Tag::List(l)) = tag.get("attributes") else {
        return;
    };
    for t in &l.0 {
        if let Tag::Compound(c) = t
            && c.get("id").and_then(Tag::as_str) == Some("minecraft:spawn_reinforcements")
            && let Some(v) = attribute_value(c)
        {
            zs_mut(m).reinforcement = v;
        }
    }
}

fn uuid_ints(u: u128) -> Vec<i32> {
    let v = vec![
        (u >> 96) as i32,
        (u >> 64) as i32,
        (u >> 32) as i32,
        u as i32,
    ];
    v
}

pub fn load(m: &mut MobData, tag: &Compound) {
    if m.kind == Kind::Giant {
        return;
    }
    let boolean = |k: &str| crate::mob::entity_nbt::get_bool(tag, k).unwrap_or(false);
    super::super::set_baby(m, boolean("IsBaby"));
    set_can_break_doors(m, boolean("CanBreakDoors"));
    load_conversion(m, tag);
    match m.kind {
        Kind::ZombieVillager => {
            let int = |k: &str| crate::mob::entity_nbt::get_int(tag, k);
            let finalized = boolean("VillagerDataFinalized");
            let data = match tag.get("VillagerData") {
                Some(Tag::Compound(c)) => Some(c.clone()),
                _ => None,
            };
            let z = zs_mut(m);
            if finalized || data.is_some() {
                z.data_finalized = true;
                if let Some(d) = data {
                    let id = |r: &soulshale_data::registry::Registry, k: &str, def: &str| {
                        let name = d.get(k).and_then(Tag::as_str).unwrap_or(def);
                        r.id(name).unwrap_or(0)
                    };
                    z.villager_type = id(
                        &soulshale_data::registry::VILLAGER_TYPE,
                        "type",
                        "minecraft:plains",
                    );
                    z.profession = id(
                        &soulshale_data::registry::VILLAGER_PROFESSION,
                        "profession",
                        "minecraft:none",
                    );
                    z.villager_level =
                        crate::mob::entity_nbt::get_int(&d, "level").map_or(1, |v| v.max(1));
                }
            }
            z.villager_xp = int("Xp").unwrap_or(0);
            if tag.get("Gossips").is_some() {
                z.gossips = Some(crate::mob::fam::village::gossip::Gossips::load(
                    tag.get("Gossips"),
                ));
            }
            z.offers = crate::mob::fam::village::merchant::load_offers(tag);
            match int("ConversionTime") {
                Some(t) if t != -1 => {
                    z.curing = true;
                    z.cure_time = t;
                    z.cure_starter = crate::mob::nbt::uuid_key_of(tag, "ConversionPlayer");
                }
                _ => {
                    z.curing = false;
                    z.cure_time = -1;
                }
            }
        }
        Kind::ZombifiedPiglin => common::load_anger(m, tag, 0),
        _ => {}
    }
}

// --- Goals --------------------------------------------------------------------------------
