export PATH="$HOME/.cargo/bin:/workspace/toolchain/usr/bin:$PATH"
export NSISDIR=/workspace/toolchain/usr/share/nsis
export LD_LIBRARY_PATH="/workspace/toolchain/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
if [ ! -d /dev/dri ] && [ ! -e /dev/nvidia0 ]; then
  export VK_DRIVER_FILES=/workspace/toolchain/usr/share/vulkan/icd.d/lvp_icd.json
fi
