fn main() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    for (name, force) in [("normal", false), ("fallback", true)] {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: force,
            apply_limit_buckets: false,
        }));
        match adapter {
            Ok(a) => { let i = a.get_info(); println!("{name}: {} backend={:?} type={:?}", i.name, i.backend, i.device_type); }
            Err(_) => println!("{name}: none"),
        }
    }
}
