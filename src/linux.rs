extern crate alloc;

use alloc::vec::Vec;
use core::ffi::c_void;
use core::ptr;
use uefi::boot::{self, LoadImageSource, MemoryType};
use uefi::fs::{FileSystem, PathBuf};
use uefi::proto::device_path::DevicePath;
use uefi::proto::device_path::build::{self, DevicePathBuilder};
use uefi::proto::loaded_image::LoadedImage;
use uefi::proto::media::load_file::LoadFile2;
use uefi::{CString16, Guid, Handle, Identify, Status, guid};
use uefi_raw::Boolean;
use uefi_raw::protocol::device_path::DevicePathProtocol;
use uefi_raw::protocol::media::LoadFile2Protocol;

use crate::config::BootEntry;

const LINUX_EFI_INITRD_MEDIA_GUID: Guid = guid!("5568e427-68fc-4f3d-ac74-ca555231cc68");

#[repr(C)]
struct InitrdLoader {
    proto: LoadFile2Protocol,
    data_ptr: *const u8,
    data_len: usize,
}

unsafe extern "efiapi" fn load_initrd_file(
    this: *mut LoadFile2Protocol,
    _file_path: *const DevicePathProtocol,
    boot_policy: Boolean,
    buffer_size: *mut usize,
    buffer: *mut c_void,
) -> Status {
    if boot_policy != Boolean::FALSE {
        return Status::UNSUPPORTED;
    }
    if this.is_null() || buffer_size.is_null() {
        return Status::INVALID_PARAMETER;
    }

    let loader = unsafe { &*(this as *const InitrdLoader) };
    let required = loader.data_len;

    if buffer.is_null() || unsafe { *buffer_size } < required {
        unsafe { *buffer_size = required };
        return Status::BUFFER_TOO_SMALL;
    }

    unsafe {
        ptr::copy_nonoverlapping(loader.data_ptr, buffer as *mut u8, required);
        *buffer_size = required;
    }
    Status::SUCCESS
}

fn read_volume_file(uefi_path: &str) -> Result<Vec<u8>, &'static str> {
    let sfs = boot::get_image_file_system(boot::image_handle())
        .map_err(|_| "failed to open boot filesystem")?;
    let mut fs = FileSystem::new(sfs);
    let cpath = CString16::try_from(uefi_path).map_err(|_| "invalid UTF-16 path")?;
    let path = PathBuf::from(cpath);
    fs.read(&path).map_err(|_| "file not found on volume")
}

fn register_initrd(initrd_bytes: &[u8]) -> Result<(Handle, Vec<u8>), &'static str> {
    let mut dp_buf = Vec::new();
    let dp = DevicePathBuilder::with_vec(&mut dp_buf)
        .push(&build::media::Vendor {
            vendor_guid: LINUX_EFI_INITRD_MEDIA_GUID,
            vendor_defined_data: &[],
        })
        .map_err(|_| "failed to build initrd device path")?
        .finalize()
        .map_err(|_| "failed to finalize initrd device path")?;

    let loader_ptr = boot::allocate_pool(MemoryType::LOADER_DATA, size_of::<InitrdLoader>())
        .map_err(|_| "out of memory for initrd protocol")?
        .as_ptr() as *mut InitrdLoader;

    unsafe {
        loader_ptr.write(InitrdLoader {
            proto: LoadFile2Protocol {
                load_file: load_initrd_file,
            },
            data_ptr: initrd_bytes.as_ptr(),
            data_len: initrd_bytes.len(),
        });
    }

    let handle = unsafe {
        boot::install_protocol_interface(None, &DevicePath::GUID, dp.as_ffi_ptr() as *const c_void)
            .map_err(|_| "failed to install initrd device path")?
    };

    unsafe {
        boot::install_protocol_interface(
            Some(handle),
            &LoadFile2::GUID,
            loader_ptr as *const c_void,
        )
        .map_err(|_| "failed to install LoadFile2 protocol")?;
    }

    Ok((handle, dp_buf))
}

pub fn boot_linux_entry(entry: &BootEntry) -> Result<(), &'static str> {
    let kernel_path = entry
        .kernel
        .as_deref()
        .ok_or("entry is missing 'kernel is ...'")?;

    let kernel_bytes = read_volume_file(kernel_path)?;
    let initrd_bytes = match entry.initrd.as_deref() {
        Some(path) => Some(read_volume_file(path)?),
        None => None,
    };

    let kernel_handle = boot::load_image(
        boot::image_handle(),
        LoadImageSource::FromBuffer {
            buffer: &kernel_bytes,
            file_path: None,
        },
    )
    .map_err(|_| "EFI load_image rejected kernel binary")?;

    let cmdline_buf: Option<CString16> = match entry.cmdline.as_deref() {
        Some(cmd) if !cmd.is_empty() => {
            Some(CString16::try_from(cmd).map_err(|_| "invalid UTF-16 cmdline")?)
        }
        _ => None,
    };

    if let Some(ref cstr) = cmdline_buf {
        let mut loaded = boot::open_protocol_exclusive::<LoadedImage>(kernel_handle)
            .map_err(|_| "failed to open LoadedImage on kernel")?;
        let byte_len = cstr.num_bytes() as u32;
        unsafe {
            loaded.set_load_options(cstr.as_ptr().cast(), byte_len);
        }
    }

    let _initrd_handle = match initrd_bytes.as_deref() {
        Some(bytes) => Some(register_initrd(bytes)?),
        None => None,
    };

    boot::start_image(kernel_handle).map_err(|_| "EFI start_image failed to boot kernel")
}
