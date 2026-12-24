//! How long the GPU works on each pass.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::Gpu;

pub struct Timer {
    /// Whether the device has a clock. Without one, only `used` is known.
    has_clock: bool,
    /// With the number of passes that there is room for.
    ready: Option<(wgpu::QuerySet, usize)>,
    buffers: Option<[wgpu::Buffer; 2]>,
    /// Whether each pass has asked for its place in this frame. The others would show the
    /// times of an earlier one.
    used: Vec<AtomicBool>,
}

/// Where a pass writes its times.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    set: Option<&'a wgpu::QuerySet>,
    first: u32,
    is_used: &'a AtomicBool,
}

impl<'a> Place<'a> {
    /// The queries for the beginning and the end, if the device has a clock.
    pub fn take(self) -> Option<(&'a wgpu::QuerySet, [Option<u32>; 2])> {
        self.is_used.store(true, Ordering::Relaxed);
        Some((self.set?, [Some(self.first), Some(self.first + 1)]))
    }
}

impl Timer {
    pub fn new(has_clock: bool) -> Self {
        Self {
            has_clock,
            ready: None,
            buffers: None,
            used: Vec::new(),
        }
    }

    /// Begins a frame with so many passes.
    pub fn begin(&mut self, gpu: &Gpu, passes: usize) {
        self.used.clear();
        self.used.resize_with(passes, AtomicBool::default);
        let is_ready = self.ready.as_ref().is_some_and(|ready| ready.1 == passes);
        if !self.has_clock || is_ready || passes == 0 {
            return;
        }
        let set = gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("pass times"),
            ty: wgpu::QueryType::Timestamp,
            count: passes as u32 * 2,
        });
        use wgpu::BufferUsages as Usage;
        let usages = [
            Usage::QUERY_RESOLVE | Usage::COPY_SRC,
            Usage::MAP_READ | Usage::COPY_DST,
        ];
        self.buffers = Some(usages.map(|usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pass times"),
                size: passes as u64 * 16,
                usage,
                mapped_at_creation: false,
            })
        }));
        self.ready = Some((set, passes));
    }

    /// Where the pass at this step writes its times.
    pub fn at(&self, step: usize) -> Option<Place<'_>> {
        Some(Place {
            set: self.ready.as_ref().map(|(set, _)| set),
            first: step as u32 * 2,
            is_used: self.used.get(step)?,
        })
    }

    /// The steps that have asked for their place in this frame.
    pub fn used(&self) -> impl Iterator<Item = bool> {
        self.used.iter().map(|used| used.load(Ordering::Relaxed))
    }

    pub fn read(
        &self,
        gpu: &Gpu,
        names: impl Iterator<Item = &'static str>,
    ) -> Vec<(&'static str, [f64; 2])> {
        let (Some((set, passes)), Some([inner, outer])) = (&self.ready, &self.buffers) else {
            return Vec::new();
        };
        // Only when the frame is done. In the same commands, Metal copies the times before
        // the last pass has written its end.
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes its work");
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.resolve_query_set(set, 0..*passes as u32 * 2, inner, 0);
        encoder.copy_buffer_to_buffer(inner, 0, outer, 0, None);
        gpu.queue.submit([encoder.finish()]);
        let bytes = gpu.read(outer);
        let ticks: &[[u64; 2]] = bytemuck::cast_slice(&bytes);
        let written = names.zip(ticks).zip(self.used());
        let written = written.filter(|((_, t), used)| *used && t[0] != 0 && t[1] >= t[0]);
        let written: Vec<_> = written.map(|(pass, _)| pass).collect();
        let first = written.iter().map(|(_, t)| t[0]).min().unwrap_or(0);
        let ms = f64::from(gpu.queue.get_timestamp_period()) / 1e6;
        let since = |tick: u64| (tick - first) as f64 * ms;
        let times = written.into_iter();
        times.map(|(name, t)| (name, t.map(since))).collect()
    }
}
