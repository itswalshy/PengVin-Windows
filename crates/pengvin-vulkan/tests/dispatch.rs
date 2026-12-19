//! Exercise the same loader and function tables used by the renderer.
use pengvin_vulkan::*;
use std::ffi::CStr;
use std::ptr::{null, null_mut};

struct Instance(VkInstance, VkInstanceFns);

impl Instance {
    fn new(extensions: &[&CStr]) -> Self {
        let lib = VulkanLibrary::load().expect("system Vulkan loader");
        let names: Vec<_> = extensions.iter().map(|s| s.as_ptr()).collect();
        let info = VkApplicationInfo {
            sType: VK_STRUCTURE_TYPE_APPLICATION_INFO,
            pNext: null(),
            pApplicationName: c"PengVIn graphics tests".as_ptr(),
            applicationVersion: 1,
            pEngineName: null(),
            engineVersion: 0,
            apiVersion: VK_API_VERSION_1_3,
        };
        let ci = VkInstanceCreateInfo {
            sType: VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
            pNext: null(),
            flags: 0,
            pApplicationInfo: &info,
            enabledLayerCount: 0,
            ppEnabledLayerNames: null(),
            enabledExtensionCount: names.len() as u32,
            ppEnabledExtensionNames: names.as_ptr(),
        };
        let mut instance = 0;
        // SAFETY: vkCreateInstance is a global function. The names and structures stay live through this call.
        unsafe {
            let create: PFN_vkCreateInstance =
                lib.load_instance_fn(0, c"vkCreateInstance").unwrap();
            assert_eq!(create(&ci, null(), &mut instance), VK_SUCCESS);
        }
        Self(instance, VkInstanceFns::load(&lib, instance).unwrap())
    }

    fn graphics_queues(&self) -> Vec<(VkPhysicalDevice, u32)> {
        let mut queues = Vec::new();
        let mut count = 0;
        // SAFETY: each query uses a live instance or its enumerated physical device.
        // Each output array is sized by the corresponding count query.
        unsafe {
            let enumerate = self.1.enumerate_physical_devices;
            assert_eq!(enumerate(self.0, &mut count, null_mut()), VK_SUCCESS);
            let mut devices = vec![0; count as usize];
            assert_eq!(
                enumerate(self.0, &mut count, devices.as_mut_ptr()),
                VK_SUCCESS
            );
            for physical in devices.into_iter().take(count as usize) {
                let mut props = std::mem::zeroed::<VkPhysicalDeviceProperties>();
                (self.1.get_physical_device_properties)(physical, &mut props);
                if props.apiVersion < VK_API_VERSION_1_3 {
                    continue;
                }
                let name = CStr::from_bytes_until_nul(&props.deviceName).unwrap();
                eprintln!("Testing {name:?}");
                let families = self.1.get_physical_device_queue_family_properties;
                let mut n = 0;
                families(physical, &mut n, null_mut());
                let mut entries = vec![VkQueueFamilyProperties::default(); n as usize];
                families(physical, &mut n, entries.as_mut_ptr());
                for (index, entry) in entries.iter().take(n as usize).enumerate() {
                    if entry.queueCount > 0 && entry.queueFlags & VK_QUEUE_GRAPHICS_BIT != 0 {
                        queues.push((physical, index as u32));
                    }
                }
            }
        }
        queues
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: the test destroys its children before releasing the instance.
        unsafe { (self.1.destroy_instance)(self.0, null()) }
    }
}

#[test]
#[ignore = "requires a Vulkan 1.3 ICD with synchronization2"]
fn submit_and_wait_for_real_queue_fence() {
    let instance = Instance::new(&[]);
    let (physical, family) = instance
        .graphics_queues()
        .into_iter()
        .next()
        .expect("graphics queue");
    let queue_info = VkDeviceQueueCreateInfo {
        sType: VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO,
        pNext: null(),
        flags: 0,
        queueFamilyIndex: family,
        queueCount: 1,
        pQueuePriorities: &1.0,
    };
    // SAFETY: the feature and creation records only contain integers and raw pointers.
    // All-zero fields request no other features, layers or device extensions.
    let mut features: VkPhysicalDeviceVulkan13Features = unsafe { std::mem::zeroed() };
    features.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES;
    features.synchronization2 = VK_TRUE;
    let ci = VkDeviceCreateInfo {
        sType: VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO,
        pNext: (&raw const features).cast(),
        flags: 0,
        queueCreateInfoCount: 1,
        pQueueCreateInfos: &queue_info,
        enabledLayerCount: 0,
        ppEnabledLayerNames: null(),
        enabledExtensionCount: 0,
        ppEnabledExtensionNames: null(),
        pEnabledFeatures: null(),
    };
    let mut device = 0;
    // SAFETY: request one queue from the selected family, then submit a fence-only
    // batch to that queue. No commands or pending resources outlive the device.
    unsafe {
        assert_eq!(
            (instance.1.create_device)(physical, &ci, null(), &mut device),
            VK_SUCCESS
        );
        let dev = VkDeviceFns::load(instance.1.get_device_proc_addr, device).unwrap();
        let mut queue = 0;
        (dev.get_device_queue)(device, family, 0, &mut queue);
        let mut fence = 0;
        let info = VkFenceCreateInfo {
            sType: VK_STRUCTURE_TYPE_FENCE_CREATE_INFO,
            pNext: null(),
            flags: 0,
        };
        assert_eq!(
            (dev.create_fence)(device, &info, null(), &mut fence),
            VK_SUCCESS
        );
        assert_eq!((dev.queue_submit2)(queue, 0, null(), fence), VK_SUCCESS);
        let result = (dev.wait_for_fences)(device, 1, &fence, VK_TRUE, 5_000_000_000);
        if result != VK_SUCCESS {
            (dev.device_wait_idle)(device);
        }
        (dev.destroy_fence)(device, fence, null());
        (dev.destroy_device)(device, null());
        assert_eq!(result, VK_SUCCESS);
    }
}

#[cfg(windows)]
#[test]
#[ignore = "requires a native Windows desktop and a Vulkan 1.3 driver"]
fn win32_surface_has_present_queue() {
    let window = pengvin_host::window::ProbeWindow::new().unwrap();
    let (module, hwnd) = window.handles();
    let instance = Instance::new(&[c"VK_KHR_surface", WIN32_SURFACE_EXTENSION]);
    let queues = instance.graphics_queues();
    let check = instance.1.get_physical_device_surface_support_khr.unwrap();
    let destroy = instance.1.destroy_surface_khr.unwrap();
    // SAFETY: the native window and instance outlive the surface. All queue
    // family indices were obtained from this instance's physical devices.
    let supported = unsafe {
        let surface = instance.1.win32_surface(instance.0, module, hwnd).unwrap();
        let found = queues.into_iter().any(|(physical, family)| {
            let mut present = 0;
            check(physical, family, surface, &mut present) == VK_SUCCESS && present == VK_TRUE
        });
        destroy(instance.0, surface, null());
        found
    };
    assert!(
        supported,
        "no graphics queue supports presentation to the HWND"
    );
}
