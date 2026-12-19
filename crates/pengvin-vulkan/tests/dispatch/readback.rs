//! Round trip one small, odd-sized image through optimal tiling and a tightly
//! packed transfer buffer. No presentation engine, shaders or title assets.
use pengvin_vulkan::*;
use std::ptr::{null, null_mut};

const EXTENT: VkExtent3D = VkExtent3D {
    width: 127,
    height: 63,
    depth: 1,
};
const BYTES: usize = (EXTENT.width * EXTENT.height * 4) as usize;

struct Transfer {
    device: VkDevice,
    vk: VkDeviceFns,
    pool: VkCommandPool,
    fence: VkFence,
    image: VkImage,
    buffer: VkBuffer,
    pixels: VkDeviceMemory,
    staging: VkDeviceMemory,
}

impl Drop for Transfer {
    fn drop(&mut self) {
        // SAFETY: these are owned handles, or null for resources not created.
        // Drain pending work even if a check panicked or the fence timed out.
        unsafe {
            let d = self.device;
            (self.vk.device_wait_idle)(d);
            (self.vk.destroy_fence)(d, self.fence, null());
            (self.vk.destroy_command_pool)(d, self.pool, null());
            (self.vk.destroy_image)(d, self.image, null());
            (self.vk.destroy_buffer)(d, self.buffer, null());
            (self.vk.free_memory)(d, self.pixels, null());
            (self.vk.free_memory)(d, self.staging, null());
            (self.vk.destroy_device)(d, null());
        }
    }
}

/// Takes ownership of a device with synchronization2 and a graphics queue.
pub(super) unsafe fn check(
    device: VkDevice,
    vk: VkDeviceFns,
    family: u32,
    props: &VkPhysicalDeviceMemoryProperties,
) {
    let mut r = Transfer {
        device,
        vk,
        pool: 0,
        fence: 0,
        image: 0,
        buffer: 0,
        pixels: 0,
        staging: 0,
    };
    let v = &r.vk;
    let image_info = VkImageCreateInfo {
        sType: VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO,
        pNext: null(),
        flags: 0,
        imageType: VK_IMAGE_TYPE_2D,
        format: VK_FORMAT_R8G8B8A8_UNORM,
        extent: EXTENT,
        mipLevels: 1,
        arrayLayers: 1,
        samples: VK_SAMPLE_COUNT_1_BIT,
        tiling: VK_IMAGE_TILING_OPTIMAL,
        usage: VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT,
        sharingMode: VK_SHARING_MODE_EXCLUSIVE,
        queueFamilyIndexCount: 0,
        pQueueFamilyIndices: null(),
        initialLayout: VK_IMAGE_LAYOUT_UNDEFINED,
    };
    let buffer_info = VkBufferCreateInfo {
        sType: VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO,
        pNext: null(),
        flags: 0,
        size: BYTES as u64,
        usage: VK_BUFFER_USAGE_TRANSFER_DST_BIT,
        sharingMode: VK_SHARING_MODE_EXCLUSIVE,
        queueFamilyIndexCount: 0,
        pQueueFamilyIndices: null(),
    };
    let allocation = |req: &VkMemoryRequirements, flags| VkMemoryAllocateInfo {
        sType: VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
        pNext: null(),
        allocationSize: req.size,
        memoryTypeIndex: (0..props.memoryTypeCount)
            .find(|&i| {
                req.memoryTypeBits & (1 << i) != 0
                    && props.memoryTypes[i as usize].propertyFlags & flags == flags
            })
            .expect("compatible memory type"),
    };

    // SAFETY: each resource has a separate allocation sized and selected
    // using its own requirements. All bindings start at aligned offset 0.
    unsafe {
        assert_eq!(
            (v.create_image)(device, &image_info, null(), &mut r.image),
            VK_SUCCESS
        );
        assert_eq!(
            (v.create_buffer)(device, &buffer_info, null(), &mut r.buffer),
            VK_SUCCESS
        );
        let mut req = std::mem::zeroed();
        (v.get_image_memory_requirements)(device, r.image, &mut req);
        assert_eq!(
            (v.allocate_memory)(device, &allocation(&req, 0), null(), &mut r.pixels),
            VK_SUCCESS
        );
        assert_eq!(
            (v.bind_image_memory)(device, r.image, r.pixels, 0),
            VK_SUCCESS
        );
        (v.get_buffer_memory_requirements)(device, r.buffer, &mut req);
        let host = VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT;
        assert_eq!(
            (v.allocate_memory)(device, &allocation(&req, host), null(), &mut r.staging),
            VK_SUCCESS
        );
        assert_eq!(
            (v.bind_buffer_memory)(device, r.buffer, r.staging, 0),
            VK_SUCCESS
        );
    }

    let pool = VkCommandPoolCreateInfo {
        sType: VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO,
        pNext: null(),
        flags: 0,
        queueFamilyIndex: family,
    };
    let mut cmd = 0;
    // SAFETY: record one primary command buffer from this queue family's pool.
    unsafe {
        assert_eq!(
            (v.create_command_pool)(device, &pool, null(), &mut r.pool),
            VK_SUCCESS
        );
        let alloc = VkCommandBufferAllocateInfo {
            sType: VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,
            pNext: null(),
            commandPool: r.pool,
            level: VK_COMMAND_BUFFER_LEVEL_PRIMARY,
            commandBufferCount: 1,
        };
        assert_eq!(
            (v.allocate_command_buffers)(device, &alloc, &mut cmd),
            VK_SUCCESS
        );
        let begin = VkCommandBufferBeginInfo {
            sType: VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,
            pNext: null(),
            flags: 0,
            pInheritanceInfo: null(),
        };
        assert_eq!((v.begin_command_buffer)(cmd, &begin), VK_SUCCESS);
        record(&r, cmd);
        assert_eq!((v.end_command_buffer)(cmd), VK_SUCCESS);
    }
    let fence = VkFenceCreateInfo {
        sType: VK_STRUCTURE_TYPE_FENCE_CREATE_INFO,
        pNext: null(),
        flags: 0,
    };
    let command = VkCommandBufferSubmitInfo {
        sType: VK_STRUCTURE_TYPE_COMMAND_BUFFER_SUBMIT_INFO,
        pNext: null(),
        commandBuffer: cmd,
        deviceMask: 1,
    };
    let submit = VkSubmitInfo2 {
        sType: VK_STRUCTURE_TYPE_SUBMIT_INFO_2,
        pNext: null(),
        flags: 0,
        waitSemaphoreInfoCount: 0,
        pWaitSemaphoreInfos: null(),
        commandBufferInfoCount: 1,
        pCommandBufferInfos: &command,
        signalSemaphoreInfoCount: 0,
        pSignalSemaphoreInfos: null(),
    };
    // SAFETY: the transfer-to-host barrier and signalled fence make the
    // coherent allocation readable. Copy bytes before unmapping.
    let bytes = unsafe {
        let mut queue = 0;
        (v.get_device_queue)(device, family, 0, &mut queue);
        assert_eq!(
            (v.create_fence)(device, &fence, null(), &mut r.fence),
            VK_SUCCESS
        );
        assert_eq!((v.queue_submit2)(queue, 1, &submit, r.fence), VK_SUCCESS);
        assert_eq!(
            (v.wait_for_fences)(device, 1, &r.fence, VK_TRUE, 5_000_000_000),
            VK_SUCCESS
        );
        let mut ptr = null_mut();
        assert_eq!(
            (v.map_memory)(device, r.staging, 0, BYTES as u64, 0, &mut ptr),
            VK_SUCCESS
        );
        let bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), BYTES).to_vec();
        (v.unmap_memory)(device, r.staging);
        bytes
    };
    for (i, rgba) in bytes.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(*rgba, [51, 102, 204, 255], "pixel {i}");
    }
}

unsafe fn record(r: &Transfer, cmd: VkCommandBuffer) {
    let range = VkImageSubresourceRange {
        aspectMask: VK_IMAGE_ASPECT_COLOR_BIT,
        levelCount: 1,
        layerCount: 1,
        ..Default::default()
    };
    let transfer = VK_PIPELINE_STAGE_2_ALL_TRANSFER_BIT;
    let write = VK_ACCESS_2_TRANSFER_WRITE_BIT;
    let dst = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;
    let src = VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL;
    let to_clear = VkImageMemoryBarrier2 {
        sType: VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2,
        pNext: null(),
        srcStageMask: 0,
        srcAccessMask: 0,
        dstStageMask: transfer,
        dstAccessMask: write,
        oldLayout: VK_IMAGE_LAYOUT_UNDEFINED,
        newLayout: dst,
        srcQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED,
        dstQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED,
        image: r.image,
        subresourceRange: range,
    };
    let to_copy = VkImageMemoryBarrier2 {
        srcStageMask: transfer,
        srcAccessMask: write,
        dstAccessMask: VK_ACCESS_2_TRANSFER_READ_BIT,
        oldLayout: dst,
        newLayout: src,
        ..to_clear
    };
    let to_host = VkMemoryBarrier2 {
        sType: VK_STRUCTURE_TYPE_MEMORY_BARRIER_2,
        pNext: null(),
        srcStageMask: transfer,
        srcAccessMask: write,
        dstStageMask: VK_PIPELINE_STAGE_2_HOST_BIT,
        dstAccessMask: VK_ACCESS_2_HOST_READ_BIT,
    };
    let region = VkBufferImageCopy2 {
        sType: VK_STRUCTURE_TYPE_BUFFER_IMAGE_COPY_2,
        pNext: null(),
        bufferOffset: 0,
        bufferRowLength: 0,
        bufferImageHeight: 0,
        imageSubresource: VkImageSubresourceLayers {
            aspectMask: VK_IMAGE_ASPECT_COLOR_BIT,
            layerCount: 1,
            ..Default::default()
        },
        imageOffset: VkOffset3D { x: 0, y: 0, z: 0 },
        imageExtent: EXTENT,
    };
    let copy = VkCopyImageToBufferInfo2 {
        sType: VK_STRUCTURE_TYPE_COPY_IMAGE_TO_BUFFER_INFO_2,
        pNext: null(),
        srcImage: r.image,
        srcImageLayout: src,
        dstBuffer: r.buffer,
        regionCount: 1,
        pRegions: &region,
    };
    let barrier = |images: &[VkImageMemoryBarrier2], memory: &[VkMemoryBarrier2]| {
        let info = VkDependencyInfo {
            sType: VK_STRUCTURE_TYPE_DEPENDENCY_INFO,
            pNext: null(),
            dependencyFlags: 0,
            memoryBarrierCount: memory.len() as u32,
            pMemoryBarriers: memory.as_ptr(),
            bufferMemoryBarrierCount: 0,
            pBufferMemoryBarriers: null(),
            imageMemoryBarrierCount: images.len() as u32,
            pImageMemoryBarriers: images.as_ptr(),
        };
        // SAFETY: both slices remain live during recording.
        unsafe { (r.vk.cmd_pipeline_barrier2)(cmd, &info) }
    };
    // SAFETY: both commands use the only color subresource, transitioned
    // in queue order, with enough space for the full tightly packed image.
    unsafe {
        barrier(&[to_clear], &[]);
        (r.vk.cmd_clear_color_image)(cmd, r.image, dst, &[0.2, 0.4, 0.8, 1.0], 1, &range);
        barrier(&[to_copy], &[]);
        (r.vk.cmd_copy_image_to_buffer2)(cmd, &copy);
        barrier(&[], &[to_host]);
    }
}
