//! How long the GPU works on each pass.

use crate::Gpu;

#[derive(Default)]
pub struct Timer {
    /// With the number of passes that there is room for.
    ready: Option<(wgpu::QuerySet, usize)>,
    buffers: Option<[wgpu::Buffer; 2]>,
}

impl Timer {
    /// Makes room for so many passes.
    pub fn begin(&mut self, gpu: &Gpu, passes: usize) {
        if self.ready.as_ref().is_some_and(|ready| ready.1 == passes) || passes == 0 {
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
    pub fn at(&self, step: usize) -> Option<(&wgpu::QuerySet, u32)> {
        let (set, _) = self.ready.as_ref()?;
        Some((set, step as u32 * 2))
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
        let written = names.zip(ticks).filter(|(_, t)| t[0] != 0 && t[1] >= t[0]);
        let written: Vec<_> = written.collect();
        let first = written.iter().map(|(_, t)| t[0]).min().unwrap_or(0);
        let ms = f64::from(gpu.queue.get_timestamp_period()) / 1e6;
        let since = |tick: u64| (tick - first) as f64 * ms;
        let times = written.into_iter();
        times.map(|(name, t)| (name, t.map(since))).collect()
    }
}
