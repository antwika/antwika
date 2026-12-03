//! Runs kernels on a wgpu device.

use crate::PRELUDE;
use crate::layout::{pack, unpack};
use antwika_ports::compute::{Compute, ComputeError};
use antwika_ports::system::{KernelInput, KernelOutput};
use std::collections::BTreeMap;
use std::sync::Mutex;
use wgpu::util::DeviceExt;

const WORKGROUP: u32 = 64;

/// A GPU, with each kernel's pipeline compiled once.
pub struct WgpuCompute {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: Mutex<BTreeMap<String, wgpu::ComputePipeline>>,
    adapter: String,
}

fn error(message: impl std::fmt::Display) -> ComputeError {
    ComputeError(message.to_string())
}

impl WgpuCompute {
    /// Opens the first GPU wgpu finds, honoring `WGPU_BACKEND` and the
    /// other wgpu environment variables.
    ///
    /// # Errors
    ///
    /// No adapter or device.
    pub fn new() -> Result<Self, ComputeError> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .map_err(error)?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .map_err(error)?;
        Ok(Self::from_device(device, queue, adapter.get_info().name))
    }

    /// Uses a device the caller already has, such as the renderer's.
    #[must_use]
    pub fn from_device(device: wgpu::Device, queue: wgpu::Queue, adapter: String) -> Self {
        let entry = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kernel columns"),
            entries: &[
                entry(0, true),
                entry(1, true),
                entry(2, false),
                entry(3, false),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kernel"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        Self {
            device,
            queue,
            layout,
            pipeline_layout,
            pipelines: Mutex::new(BTreeMap::new()),
            adapter,
        }
    }

    /// The GPU's name.
    #[must_use]
    pub fn adapter(&self) -> &str {
        &self.adapter
    }

    fn pipeline(&self, wgsl: &str) -> Result<wgpu::ComputePipeline, ComputeError> {
        let mut pipelines = self
            .pipelines
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(pipeline) = pipelines.get(wgsl) {
            return Ok(pipeline.clone());
        }
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("kernel"),
                source: wgpu::ShaderSource::Wgsl(format!("{PRELUDE}\n{wgsl}").into()),
            });
        let pipeline = self
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("kernel"),
                layout: Some(&self.pipeline_layout),
                module: &module,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            });
        if let Some(failure) = pollster::block_on(scope.pop()) {
            return Err(error(failure));
        }
        pipelines.insert(wgsl.to_string(), pipeline.clone());
        Ok(pipeline)
    }
}

fn storage(device: &wgpu::Device, words: &[u32], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    // Bindings may not be empty, so every buffer ends with a spare word.
    let mut padded = words.to_vec();
    padded.push(0);
    let bytes: Vec<u8> = padded.iter().flat_map(|word| word.to_le_bytes()).collect();
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("kernel column"),
        contents: &bytes,
        usage: wgpu::BufferUsages::STORAGE | usage,
    })
}

impl Compute for WgpuCompute {
    fn run(
        &self,
        wgsl: &str,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), ComputeError> {
        let pipeline = self.pipeline(wgsl)?;
        let packed = pack(input, output);
        if packed.invocations == 0 {
            return Ok(());
        }
        let header = storage(&self.device, &packed.header, wgpu::BufferUsages::empty());
        let data = storage(&self.device, &packed.data, wgpu::BufferUsages::empty());
        let out = storage(&self.device, &packed.out, wgpu::BufferUsages::COPY_SRC);
        let merged = storage(&self.device, &packed.merged, wgpu::BufferUsages::COPY_SRC);
        // The written values, then the accumulators, read back at once.
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kernel readback"),
            size: out.size() + merged.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kernel columns"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: header.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: data.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: out.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: merged.as_entire_binding(),
                },
            ],
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("kernel"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("kernel"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(packed.invocations.div_ceil(WORKGROUP), 1, 1);
        }
        encoder.copy_buffer_to_buffer(&out, 0, &staging, 0, out.size());
        encoder.copy_buffer_to_buffer(&merged, 0, &staging, out.size(), merged.size());
        self.queue.submit([encoder.finish()]);
        staging.map_async(wgpu::MapMode::Read, .., |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(error)?;
        let words: Vec<u32> = staging
            .get_mapped_range(..)
            .map_err(error)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&bytes| u32::from_le_bytes(bytes))
            .collect();
        let (values, accumulators) =
            words.split_at(usize::try_from(out.size() / 4).unwrap_or(words.len()));
        unpack(&packed, values, accumulators, output);
        Ok(())
    }
}

#[cfg(test)]
/// One test at a time on the GPU: the software Vulkan driver the tests
/// run on without a GPU crashes, now and then, with devices made on
/// several threads at once.
fn gpu() -> std::sync::MutexGuard<'static, ()> {
    static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());
    GPU.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::storage::SparseSet;
    use antwika_ports::system::ColumnWrite;

    const COPY_PLUS_TICK: &str = "
        @compute @workgroup_size(64)
        fn main(@builtin(global_invocation_id) id: vec3<u32>) {
            if (id.x >= write_len(0u)) { return; }
            let slot = write_slot(0u, id.x);
            var value = write_get(0u, id.x, 0u) + tick_low() + seed_low();
            if (read_has(0u, slot) && is_alive(slot, 0u)) {
                value = read_get(0u, slot, 0u) * 10u;
            }
            write_set(0u, id.x, 0u, value);
        }";

    fn run(
        compute: &WgpuCompute,
        wgsl: &str,
        slots: &mut Vec<u32>,
        values: &mut Vec<u32>,
    ) -> Result<(), ComputeError> {
        let read = SparseSet::from_parts(1, vec![1, 2], vec![4, 5]).unwrap();
        let reads = [read.view()];
        let config = BTreeMap::new();
        let input = KernelInput {
            tick: 100,
            seed: 7,
            lineage: 0,
            frame: 0,
            generations: &[0, 0, 1],
            reads: &reads,
            write_ids: &[],
            config: &config,
            inputs: &[],
        };
        let mut output = KernelOutput {
            writes: vec![ColumnWrite {
                words: 1,
                slots,
                values,
                merge: &[],
            }],
            commands: vec![],
        };
        compute.run(wgsl, &input, &mut output)
    }

    #[test]
    fn runs_a_kernel_over_columns_and_caches_its_pipeline() {
        let _gpu = gpu();
        let compute = WgpuCompute::new().expect("a GPU or a software Vulkan driver");
        assert!(!compute.adapter().is_empty());
        let (mut slots, mut values) = ((0..3).collect::<Vec<u32>>(), vec![1, 1, 1]);
        run(&compute, COPY_PLUS_TICK, &mut slots, &mut values).unwrap();
        // Slot 0 has no read value, slot 2 is dead at generation 0.
        assert_eq!(values, vec![108, 40, 108]);
        run(&compute, COPY_PLUS_TICK, &mut slots, &mut values).unwrap();
        assert_eq!(values, vec![215, 40, 215]);
        let (mut none, mut empty) = (vec![], vec![]);
        run(&compute, COPY_PLUS_TICK, &mut none, &mut empty).unwrap();
    }

    #[test]
    fn reports_kernels_that_do_not_compile() {
        let _gpu = gpu();
        let compute = WgpuCompute::new().expect("a GPU or a software Vulkan driver");
        let (mut slots, mut values) = (vec![0], vec![0]);
        assert!(run(&compute, "fn main( {", &mut slots, &mut values).is_err());
    }
}

#[cfg(test)]
mod merging {
    use super::*;
    use antwika_domain::schema::{FieldKind, Merge};
    use antwika_ports::system::ColumnWrite;

    /// Every invocation contributes to the one value of column 1: half a
    /// billion each to the sum, its index to the least and the most, and
    /// whether it is the last to `any`.
    const CROWD: &str = "
        @compute @workgroup_size(64)
        fn main(@builtin(global_invocation_id) id: vec3<u32>) {
            if (id.x >= write_len(0u)) { return; }
            let goal = write_index(1u, 7u);
            merge_sum_i(1u, goal, 0u, 500000000);
            merge_sum_i(1u, goal, 1u, -1);
            merge_min_i(1u, goal, 2u, i32(id.x) - 100);
            merge_max_i(1u, goal, 3u, i32(id.x) - 100);
            merge_any(1u, goal, 4u, id.x == write_len(0u) - 1u);
            merge_all(1u, goal, 5u, id.x > 0u);
            merge_sum_u(1u, goal, 6u, 1u);
            merge_min_u(1u, goal, 7u, id.x + 5u);
            merge_max_u(1u, goal, 8u, id.x);
            if (write_index(1u, 9u) != ABSENT) { write_set(0u, id.x, 0u, 1u); }
        }";

    #[test]
    fn many_invocations_merge_into_one_value_in_any_order() {
        let _gpu = gpu();
        let compute = WgpuCompute::new().expect("a GPU or a software Vulkan driver");
        let rule = |merge, kind| Merge::word_code(Some(merge), kind);
        let rules = [
            rule(Merge::Sum, FieldKind::I32),
            rule(Merge::Sum, FieldKind::Fx),
            rule(Merge::Min, FieldKind::I32),
            rule(Merge::Max, FieldKind::Fx),
            rule(Merge::Any, FieldKind::Bool),
            rule(Merge::All, FieldKind::Bool),
            rule(Merge::Sum, FieldKind::U32),
            rule(Merge::Min, FieldKind::U32),
            rule(Merge::Max, FieldKind::U32),
        ];
        let identity: Vec<u32> = rules
            .iter()
            .map(|&code| {
                let (merge, kind) = Merge::from_word_code(code).unwrap();
                merge.identity(kind)
            })
            .collect();
        let config = BTreeMap::new();
        let input = KernelInput {
            tick: 0,
            seed: 0,
            lineage: 0,
            frame: 0,
            generations: &[],
            reads: &[],
            write_ids: &[],
            config: &config,
            inputs: &[],
        };
        let crowd: Vec<u32> = (0..256).collect();
        let mut marks = vec![0; 256];
        let mut values = identity.clone();
        let mut output = KernelOutput {
            writes: vec![
                ColumnWrite {
                    words: 1,
                    slots: &crowd,
                    values: &mut marks,
                    merge: &[],
                },
                ColumnWrite {
                    words: 9,
                    slots: &[7],
                    values: &mut values,
                    merge: &rules,
                },
            ],
            commands: vec![],
        };
        compute.run(CROWD, &input, &mut output).unwrap();
        drop(output);
        let signed = |word: u32| word.cast_signed();
        // 128 billion, limited to the top; -256 exactly.
        assert_eq!(signed(values[0]), i32::MAX);
        assert_eq!(signed(values[1]), -256);
        assert_eq!((signed(values[2]), signed(values[3])), (-100, 155));
        assert_eq!((values[4], values[5]), (1, 0));
        assert_eq!((values[6], values[7], values[8]), (256, 5, 255));
        assert!(marks.iter().all(|&mark| mark == 0), "slot 9 is not written");
    }
}
