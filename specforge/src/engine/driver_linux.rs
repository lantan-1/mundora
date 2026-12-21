//! Driver selection runs at program entry, before libraries start worker threads.
use std::{env,fs,path::Path};
pub fn configure(){
    // Select the local software ICD only on minimal Linux hosts without a
    // visible graphics device or a configured system/user driver. This must
    // run before any graphics or worker threads are started.
    {
        let software="/opt/meta-chromium/vk_swiftshader_icd.json";
        let paths=["/etc/vulkan/icd.d","/usr/share/vulkan/icd.d","/usr/local/share/vulkan/icd.d"];
        let configured=|path:&Path|fs::read_dir(path).is_ok_and(|d|d.flatten().any(|e|e.path().extension().is_some_and(|x|x=="json")));
        if env::var_os("VK_DRIVER_FILES").is_none()&&env::var_os("VK_ICD_FILENAMES").is_none()
            &&env::var_os("VK_ADD_DRIVER_FILES").is_none()&&!Path::new("/dev/dri").exists()
            &&!Path::new("/dev/nvidiactl").exists()&&Path::new(software).is_file()
            &&!paths.iter().any(|path|configured(Path::new(path)))
            &&!env::var_os("HOME").is_some_and(|home|configured(&Path::new(&home).join(".local/share/vulkan/icd.d"))) {
            env::set_var("VK_DRIVER_FILES",software);
        }
    }
}
