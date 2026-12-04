//! `soulshale.slots`: the host side of [`soulshale_abi::v2::slots`].

#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the types of the definition"
)]
use soulshale_abi::v2::slots::*;
#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the generated code names the definition's types"
)]
use soulshale_abi::v2::{
    Aabb, BlockBox, BlockPos, BlockState, Bool, Bytes, Ctx, DataValue, Each, In, InOut, ItemStack,
    Items, ItemsMut, Key, Location, Opt, Owner, PluginId, Ptr, Str, Text, Uuid, Value, Vec3,
    WorldHandle,
};

soulshale_abi::soulshale_slots!(crate::v2::generate::host_interface {
    global SlotsGlobal, read SlotsRead, write SlotsWrite, host SlotsHost;
});

use std::ffi::c_void;
use std::sync::PoisonError;

use soulshale_abi::{self as v1, v2::status};

use crate::v2::{Error, HostCall, Result};
use crate::{Inner, PermissionProvider, Plugin, SendPtr};

impl Inner {
    /// Refuses a registration of a provider outside `load`; `Ok(false)` during a development
    /// reload, where the old build's provider stays until a restart.
    fn may_provide(&self, plugin: &Plugin, what: &str) -> Result<bool> {
        if self.is_reloading(plugin) {
            log::warn!(
                "[{}] a new {what} takes effect after a restart",
                plugin.id()
            );
            return Ok(false);
        }
        if !self.may_register(plugin) {
            return Err(Error::wrong_phase());
        }
        Ok(true)
    }

    /// Refuses a provider built for another data version.
    fn check_data_version(&self, plugin: &Plugin, what: &str, version: i32) -> Result<()> {
        if version != 0 && version != self.settings.data_version {
            log::error!(
                "Plugin {}: its {what} is built for data version {version}, this server has {}",
                plugin.id(),
                self.settings.data_version
            );
            return Err(Error::new(
                status::UNSUPPORTED,
                "built for another data version",
            ));
        }
        Ok(())
    }

    /// Fills the `chunk-generator` slot.
    pub(crate) fn provide_generator(
        &self,
        plugin: &Plugin,
        table: &v1::ChunkGeneratorProvider,
    ) -> Result<()> {
        if !self.may_provide(plugin, "chunk generator")? {
            return Ok(());
        }
        if !plugin
            .manifest
            .provides
            .iter()
            .any(|p| p == "chunk-generator")
        {
            log::error!(
                "Plugin {} provides a chunk generator but does not declare it: add \
                 provides = [\"chunk-generator\"] to its plugin.toml",
                plugin.id()
            );
            return Err(Error::new(status::UNSUPPORTED, "the slot is not declared"));
        }
        self.check_data_version(plugin, "chunk generator", table.data_version)?;
        let mut slot = self
            .generator
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((other, _)) = slot.as_ref() {
            let other = self
                .plugin(*other)
                .map(|p| p.id().to_owned())
                .unwrap_or_default();
            log::error!(
                "Slot chunk-generator is already filled by plugin {other}; plugin {} cannot replace it",
                plugin.id()
            );
            return Err(Error::new(status::ERROR, "the slot is taken"));
        }
        *slot = Some((plugin.local, *table));
        Ok(())
    }

    /// Adds a named generator.
    pub(crate) fn add_generator(
        &self,
        plugin: &Plugin,
        name: &str,
        table: &v1::ChunkGeneratorProvider,
    ) -> Result<()> {
        if !self.may_provide(plugin, &format!("generator {name}"))? {
            return Ok(());
        }
        if !crate::generator::valid_generator_name(name) {
            return Err(Error::invalid(format!("{name:?} is no generator name")));
        }
        self.check_data_version(plugin, &format!("generator {name}"), table.data_version)?;
        let mut named = self
            .named_generators
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((_, other, kept)) = named.iter_mut().find(|(n, _, _)| n == name) {
            // A restarted plugin registers its generator again: worlds that use it keep it.
            if *other == plugin.local && self.is_restarting(plugin) {
                *kept = *table;
                return Ok(());
            }
            let other = self
                .plugin(*other)
                .map(|p| p.id().to_owned())
                .unwrap_or_default();
            log::error!(
                "Generator {name} is already registered by plugin {other}; plugin {} cannot \
                 register it too",
                plugin.id()
            );
            return Err(Error::new(status::ERROR, "the name is taken"));
        }
        named.push((name.to_owned(), plugin.local, *table));
        Ok(())
    }

    /// Adds a chunk populator.
    pub(crate) fn add_populator(
        &self,
        plugin: &Plugin,
        table: &v1::ChunkPopulatorProvider,
    ) -> Result<()> {
        if !self.may_provide(plugin, "chunk populator")? {
            return Ok(());
        }
        if (table.size as usize) < size_of::<v1::ChunkPopulatorProvider>()
            || !matches!(
                table.stage,
                gen_stage::AFTER_SURFACE | gen_stage::AFTER_FEATURES
            )
        {
            return Err(Error::invalid("invalid populator"));
        }
        self.check_data_version(plugin, "chunk populator", table.data_version)?;
        self.populators
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((plugin.local, *table));
        Ok(())
    }

    /// Makes `plugin` the permission provider.
    pub(crate) fn set_permission_provider(
        &self,
        plugin: &Plugin,
        check: PermissionFn,
        user: *mut c_void,
    ) -> Result<()> {
        if !self.may_register(plugin) {
            return Err(Error::wrong_phase());
        }
        let mut provider = self
            .permission
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(existing) = provider.as_ref()
            && existing.plugin != plugin.local
        {
            let other = self.plugin(existing.plugin).map(|p| p.id().to_owned());
            log::error!(
                "Plugin {} cannot become the permission provider: {} already is",
                plugin.id(),
                other.unwrap_or_default()
            );
            return Err(Error::new(
                status::ERROR,
                "another plugin is the permission provider",
            ));
        }
        *provider = Some(PermissionProvider {
            plugin: plugin.local,
            check,
            user: SendPtr(user),
        });
        Ok(())
    }
}

/// An ABI 2 generator behind the ABI 1 table the generator adapters drive.
struct Generator {
    spec: GeneratorSpec,
}

/// An instance of an ABI 2 generator.
struct Instance {
    spec: GeneratorSpec,
    instance: *mut c_void,
}

/// The ABI 1 table of an ABI 2 generator: the functions convert the records. The generator
/// lives as long as the plugin's library (generators are never removed).
fn generator_table(spec: &GeneratorSpec) -> v1::ChunkGeneratorProvider {
    v1::ChunkGeneratorProvider {
        size: v1::size_of::<v1::ChunkGeneratorProvider>(),
        data_version: 0,
        user: Box::into_raw(Box::new(Generator { spec: *spec })).cast(),
        create: generator_create,
        generate: generator_generate,
        destroy: generator_destroy,
        steps: Some(generator_steps),
        run_step: Some(generator_run_step),
    }
}

/// The ABI 2 record of a world.
///
/// # Safety
/// `world` is valid for the call.
unsafe fn gen_world(world: &v1::WorldInfo) -> GenWorld {
    GenWorld {
        size: crate::v2::table_size::<GenWorld>(),
        dimension: world.dimension,
        min_y: world.min_y,
        height: world.height,
        seed: world.seed,
        name: world.name,
        generator_id: world.generator_id,
        biomes: Items {
            ptr: world.biomes,
            len: world.biome_count,
        },
    }
}

/// The ABI 2 records of a batch of chunks.
///
/// # Safety
/// `chunks` holds `count` records `stride` bytes apart, valid for the call.
unsafe fn gen_chunks(chunks: *const v1::GenChunk, count: usize, stride: usize) -> Vec<GenChunk> {
    (0..count)
        .map(|i| {
            // SAFETY: guaranteed by the caller.
            let c = unsafe { &*chunks.byte_add(i * stride) };
            GenChunk {
                size: crate::v2::table_size::<GenChunk>(),
                x: c.x,
                z: c.z,
                radius: c.radius,
                min_y: c.min_y,
                height: c.height,
                blocks: ItemsMut {
                    ptr: c.blocks,
                    len: c.len,
                },
                biomes: ItemsMut {
                    ptr: c.biomes,
                    len: c.biomes_len,
                },
            }
        })
        .collect()
}

unsafe extern "C" fn generator_create(
    user: *mut c_void,
    world: *const v1::WorldInfo,
    instance: *mut *mut c_void,
) -> v1::Status {
    // SAFETY: the host passes its own `Generator`, a world record and an output.
    let (Some(generator), Some(world)) = (unsafe { user.cast::<Generator>().as_ref() }, unsafe {
        world.as_ref()
    }) else {
        return status::INVALID_ARGUMENT;
    };
    let spec = generator.spec;
    // SAFETY: the record is valid for the call.
    let info = unsafe { gen_world(world) };
    let mut created = std::ptr::null_mut();
    // SAFETY: the plugin's function and user data; the records are valid for the call.
    let s = unsafe { (spec.create)(spec.user, &raw const info, &raw mut created) };
    let out = if s == status::OK && !created.is_null() {
        Box::into_raw(Box::new(Instance {
            spec,
            instance: created,
        }))
        .cast()
    } else {
        std::ptr::null_mut()
    };
    // SAFETY: the host's output for the call.
    unsafe { instance.write(out) };
    s
}

unsafe extern "C" fn generator_generate(
    _instance: *mut c_void,
    _chunks: *const v1::GenChunk,
    _count: usize,
    _stride: usize,
) -> v1::Status {
    // ABI 2 instances always report steps: the adapter calls `run_step` only.
    status::UNSUPPORTED
}

unsafe extern "C" fn generator_destroy(instance: *mut c_void) {
    if instance.is_null() {
        return;
    }
    // SAFETY: an instance `generator_create` made, destroyed once by the adapter.
    let instance = unsafe { Box::from_raw(instance.cast::<Instance>()) };
    // SAFETY: the plugin's own instance.
    unsafe { (instance.spec.destroy)(instance.instance) };
}

unsafe extern "C" fn generator_steps(
    instance: *mut c_void,
    out: *mut v1::GenStepMask,
) -> v1::Status {
    // SAFETY: an instance `generator_create` made.
    let Some(instance) = (unsafe { instance.cast::<Instance>().as_ref() }) else {
        return status::INVALID_ARGUMENT;
    };
    // SAFETY: the plugin's instance; the mask records have the same layout.
    unsafe { (instance.spec.steps)(instance.instance, out.cast::<GenStepMask>()) }
}

unsafe extern "C" fn generator_run_step(
    instance: *mut c_void,
    step: u32,
    chunks: *const v1::GenChunk,
    count: usize,
    stride: usize,
) -> v1::Status {
    // SAFETY: an instance `generator_create` made.
    let Some(instance) = (unsafe { instance.cast::<Instance>().as_ref() }) else {
        return status::INVALID_ARGUMENT;
    };
    // SAFETY: the adapter passes `count` records `stride` bytes apart.
    let chunks = unsafe { gen_chunks(chunks, count, stride) };
    // SAFETY: the plugin's instance; the records are valid for the call.
    unsafe { (instance.spec.run_step)(instance.instance, step, Items::new(&chunks)) }
}

/// The ABI 1 table of an ABI 2 populator (see [`generator_table`]).
fn populator_table(spec: &PopulatorSpec) -> v1::ChunkPopulatorProvider {
    v1::ChunkPopulatorProvider {
        size: v1::size_of::<v1::ChunkPopulatorProvider>(),
        data_version: 0,
        stage: spec.stage,
        user: Box::into_raw(Box::new(*spec)).cast(),
        populate: populator_populate,
    }
}

unsafe extern "C" fn populator_populate(
    user: *mut c_void,
    world: *const v1::WorldInfo,
    chunks: *const v1::GenChunk,
    count: usize,
    stride: usize,
) -> v1::Status {
    // SAFETY: the host passes its own `PopulatorSpec` and a world record.
    let (Some(spec), Some(world)) = (unsafe { user.cast::<PopulatorSpec>().as_ref() }, unsafe {
        world.as_ref()
    }) else {
        return status::INVALID_ARGUMENT;
    };
    // SAFETY: the records are valid for the call.
    let (info, chunks) = unsafe { (gen_world(world), gen_chunks(chunks, count, stride)) };
    // SAFETY: the plugin's function and user data; the records are valid for the call.
    unsafe { (spec.populate)(spec.user, &raw const info, Items::new(&chunks)) }
}

const _: () = assert!(
    size_of::<GenStepMask>() == size_of::<v1::GenStepMask>()
        && std::mem::offset_of!(GenStepMask, plugin)
            == std::mem::offset_of!(v1::GenStepMask, plugin)
);

impl SlotsHost for HostCall<'_> {
    fn generator(&self, spec: &GeneratorSpec) -> Result<()> {
        if (spec.size as usize) < size_of::<GeneratorSpec>() {
            return Err(Error::invalid("the generator spec is too small"));
        }
        if spec.flags & generator_flag::REPLACE != 0 {
            self.inner
                .provide_generator(self.plugin, &generator_table(spec))
        } else {
            // SAFETY: the plugin's string is valid for the call.
            let name = unsafe { crate::v2::generate::str_arg(spec.name) }?;
            self.inner
                .add_generator(self.plugin, name, &generator_table(spec))
        }
    }

    fn populator(&self, spec: &PopulatorSpec) -> Result<()> {
        if (spec.size as usize) < size_of::<PopulatorSpec>() {
            return Err(Error::invalid("the populator spec is too small"));
        }
        self.inner
            .add_populator(self.plugin, &populator_table(spec))
    }

    fn permissions(&self, provider: PermissionFn, user: Ptr) -> Result<()> {
        self.inner
            .set_permission_provider(self.plugin, provider, user.cast_mut())
    }
}
