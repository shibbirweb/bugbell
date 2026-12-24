//! Which graphics driver Bugbell uses on Linux. Without a graphics card, as in many virtual machines, Vulkan has only a
//! software driver, and an older one (Mesa 23.2 on Ubuntu 22.04) leaves windows empty without an error. OpenGL's software
//! driver draws them.

use std::os::unix::process::CommandExt as _;
use std::pin::pin;
use std::process::Command;
use std::task::{Context, Poll, Waker};

use wgpu::{Adapter, Backend, Backends, DeviceType, Instance, InstanceDescriptor};

/// Name the Vulkan drivers to load, the first one also for older systems.
const DRIVER_VARIABLES: [&str; 2] = ["VK_ICD_FILENAMES", "VK_DRIVER_FILES"];

/// Names no file, so Vulkan finds no driver and GPUI takes OpenGL.
const NO_VULKAN_DRIVER: &str = "/bugbell-uses-opengl";

/// Starts this program again without Vulkan when Vulkan could only draw in software. The variables have to be there from
/// the start, because the graphics libraries read them on their own threads. Call it first.
pub fn avoid_software_vulkan() {
    let is_chosen_already = DRIVER_VARIABLES.iter().any(|name| std::env::var_os(name).is_some());
    if is_chosen_already || !should_use_opengl(&find_drivers()) {
        return;
    }
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let error = Command::new(program)
        .args(std::env::args_os().skip(1))
        .envs(DRIVER_VARIABLES.map(|name| (name, NO_VULKAN_DRIVER)))
        .exec();
    eprintln!("bugbell: cannot start again with OpenGL: {error}");
}

/// Programs Bugbell opens, such as the terminal, choose their driver themselves.
pub fn keep_choice_from(command: &mut Command) {
    for name in DRIVER_VARIABLES {
        if std::env::var_os(name).is_some_and(|value| value == NO_VULKAN_DRIVER) {
            command.env_remove(name);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Driver {
    Vulkan { is_software: bool },
    OpenGl,
}

pub fn should_use_opengl(drivers: &[Driver]) -> bool {
    drivers.contains(&Driver::OpenGl)
        && drivers.contains(&Driver::Vulkan { is_software: true })
        && !drivers.contains(&Driver::Vulkan { is_software: false })
}

fn find_drivers() -> Vec<Driver> {
    let instance = Instance::new(InstanceDescriptor {
        backends: Backends::VULKAN | Backends::GL,
        ..InstanceDescriptor::new_without_display_handle()
    });
    let search = pin!(instance.enumerate_adapters(Backends::all()));
    // Only in a browser does this take more than one step.
    match search.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(adapters) => adapters.iter().filter_map(driver_of).collect(),
        Poll::Pending => Vec::new(),
    }
}

fn driver_of(adapter: &Adapter) -> Option<Driver> {
    let info = adapter.get_info();
    match info.backend {
        Backend::Vulkan => Some(Driver::Vulkan {
            is_software: info.device_type == DeviceType::Cpu,
        }),
        Backend::Gl => Some(Driver::OpenGl),
        _ => None,
    }
}
