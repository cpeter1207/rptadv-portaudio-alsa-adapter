//! Scalar physical fakes derived from the accepted C5 lifecycle fixture.
//! Every advertised endpoint is fake or explicitly unsupported, never hardware.
use super::abi::*;
use super::{AtomicUsize, Ordering, size_of};
use std::ffi::c_char;
pub(super) static UNEXPECTED: AtomicUsize = AtomicUsize::new(0);
pub(super) static LAST_OPERATION: AtomicUsize = AtomicUsize::new(0);
struct Mixer {
    level: u32,
    enabled: u32,
}
fn copy_string<const N: usize>(out: &mut [c_char; N], bytes: &[u8]) {
    out.fill(0);
    for (out, byte) in out.iter_mut().zip(bytes) {
        *out = *byte as c_char;
    }
}
pub(super) unsafe extern "C" fn select(
    _: *const rptadv_audio_usb_device_selector,
    out: *mut rptadv_audio_usb_device_match,
) -> i32 {
    let out = unsafe { &mut *out };
    out.abi_version = 2;
    copy_string(&mut out.usb_interface_path, b"3-1:1.0");
    copy_string(&mut out.usb_serial, b"C5");
    out.selection = rptadv_audio_usb_device_selection {
        struct_size: size_of::<rptadv_audio_usb_device_selection>() as u32,
        abi_version: 2,
        alsa_card_index: 1,
        input_device_index: 0,
        output_device_index: 1,
    };
    0
}
pub(super) unsafe extern "C" fn mixer_create(
    _: *const rptadv_audio_usb_mixer_config,
    out: *mut *mut rptadv_audio_mixer,
) -> i32 {
    unsafe {
        *out = Box::into_raw(Box::new(Mixer {
            level: 500,
            enabled: 1,
        }))
        .cast();
    }
    0
}
pub(super) unsafe extern "C" fn mixer_destroy(raw: *mut rptadv_audio_mixer) {
    drop(unsafe { Box::from_raw(raw.cast::<Mixer>()) });
}
pub(super) unsafe extern "C" fn range(
    _: *const rptadv_audio_mixer,
    min: *mut i64,
    max: *mut i64,
) -> i32 {
    unsafe {
        *min = 0;
        *max = 2000;
    }
    0
}
pub(super) unsafe extern "C" fn get_i64(raw: *const rptadv_audio_mixer, value: *mut i64) -> i32 {
    unsafe {
        *value = i64::from((*raw.cast::<Mixer>()).level) * 2;
    }
    0
}
pub(super) unsafe extern "C" fn set_i64(raw: *mut rptadv_audio_mixer, value: i64) -> i32 {
    unsafe {
        (*raw.cast::<Mixer>()).level = (value / 2) as u32;
    }
    0
}
pub(super) unsafe extern "C" fn get(raw: *const rptadv_audio_mixer, value: *mut u32) -> i32 {
    unsafe {
        *value = (*raw.cast::<Mixer>()).level;
    }
    0
}
pub(super) unsafe extern "C" fn set(raw: *mut rptadv_audio_mixer, value: u32) -> i32 {
    unsafe {
        (*raw.cast::<Mixer>()).level = value;
    }
    0
}
pub(super) unsafe extern "C" fn get_switch(raw: *const rptadv_audio_mixer, value: *mut u32) -> i32 {
    unsafe {
        *value = (*raw.cast::<Mixer>()).enabled;
    }
    0
}
pub(super) unsafe extern "C" fn set_switch(raw: *mut rptadv_audio_mixer, value: u32) -> i32 {
    unsafe {
        (*raw.cast::<Mixer>()).enabled = value;
    }
    0
}
pub(super) unsafe extern "C" fn paths(
    _: *const c_char,
    out: *mut rptadv_audio_cm119_mixer_paths,
) -> i32 {
    let out = unsafe { &mut *out };
    out.abi_version = 2;
    out.rx_capture_path_count = 1;
    out.tx_playback_path_count = 2;
    out.sidetone_path_count = 1;
    out.rx_compatibility_switch_path_count = 1;
    for (path, name, direction, capabilities) in [
        (&mut out.rx_capture_paths[0], &b"rx"[..], 0, 3),
        (&mut out.tx_playback_paths[0], &b"tx-a"[..], 1, 3),
        (&mut out.sidetone_paths[0], &b"side"[..], 1, 3),
        (
            &mut out.rx_compatibility_switch_paths[0],
            &b"compat"[..],
            1,
            2,
        ),
    ] {
        copy_string(&mut path.element, name);
        path.direction = direction;
        path.capabilities = capabilities;
    }
    out.tx_playback_paths[1] = out.tx_playback_paths[0];
    copy_string(&mut out.tx_playback_paths[1].element, b"tx-b");
    0
}
unsafe extern "C" fn probe(
    _: *const rptadv_gpio_device_config,
    out: *mut rptadv_gpio_device_info,
) -> i32 {
    unsafe {
        (*out).present = 1;
    }
    0
}
unsafe extern "C" fn gpio_open(
    _: *const rptadv_gpio_device_config,
    out: *mut *mut rptadv_gpio_device,
) -> i32 {
    unsafe {
        *out = Box::into_raw(Box::new(0_u8)).cast();
    }
    0
}
unsafe extern "C" fn gpio_close(raw: *mut rptadv_gpio_device) {
    drop(unsafe { Box::from_raw(raw.cast::<u8>()) });
}
unsafe extern "C" fn gpio_service(_: *mut rptadv_gpio_device) -> i32 {
    0
}
unsafe extern "C" fn gpio_publish(
    _: *mut rptadv_gpio_device,
    _: *const rptadv_gpio_output_action,
) -> i32 {
    0
}
unsafe extern "C" fn inputs(
    _: *const rptadv_gpio_device,
    out: *mut rptadv_gpio_input_snapshot,
) -> i32 {
    unsafe {
        (*out).abi_version = 1;
        (*out).online = 1;
        (*out).cor_active = 0;
        (*out).ctcss_active = 1;
    }
    0
}
unsafe extern "C" fn gpio_stats(
    _: *const rptadv_gpio_device,
    out: *mut rptadv_gpio_device_stats,
) -> i32 {
    unsafe {
        (*out).abi_version = 1;
        (*out).online = 1;
        (*out).input_read_count = 1;
    }
    0
}
unsafe extern "C" fn discover(_: *mut rptadv_gpio_device_list) -> i32 {
    0
}
unsafe extern "C" fn eeprom(_: *mut rptadv_gpio_device, out: *mut rptadv_gpio_eeprom_image) -> i32 {
    unsafe {
        (*out).abi_version = 1;
        (*out).checksum_valid = 1;
        (*out).magic_valid = 1;
    }
    0
}
unsafe extern "C" fn capabilities(
    _: *const rptadv_gpio_device,
    out: *mut rptadv_gpio_port_capabilities,
) -> i32 {
    unsafe {
        (*out).input_pin_mask = 0xfb;
        (*out).output_pin_mask = 0xfb;
    }
    0
}

unsafe extern "C" fn unsupported_gpio_device_write_eeprom(
    _device: *mut rptadv_gpio_device,
    _image: *mut rptadv_gpio_eeprom_image,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(5, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_open(
    _config: *const rptadv_gpio_parallel_config,
    _device: *mut *mut rptadv_gpio_parallel_device,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(6, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_publish_outputs(
    _device: *mut rptadv_gpio_parallel_device,
    _action: *const rptadv_gpio_parallel_output_action,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(7, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_service(
    _device: *mut rptadv_gpio_parallel_device,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(8, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_control_write_data(
    _device: *mut rptadv_gpio_parallel_device,
    _data: u32,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(9, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_get_inputs(
    _device: *const rptadv_gpio_parallel_device,
    _snapshot: *mut rptadv_gpio_parallel_input_snapshot,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(10, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_get_stats(
    _device: *const rptadv_gpio_parallel_device,
    _stats: *mut rptadv_gpio_parallel_stats,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(11, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_device_publish_inverting_pulse(
    _device: *mut rptadv_gpio_device,
    _action: *const rptadv_gpio_cm119_inverting_pulse_action,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(12, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_publish_inverting_pulse(
    _device: *mut rptadv_gpio_parallel_device,
    _action: *const rptadv_gpio_parallel_inverting_pulse_action,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(13, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn gpio_schedule_inverting_pulse(
    _device: *mut rptadv_gpio_device,
    _action: *const rptadv_gpio_cm119_scheduled_inverting_pulse_action,
) -> rptadv_gpio_result {
    0
}

unsafe extern "C" fn unsupported_gpio_parallel_schedule_inverting_pulse(
    _device: *mut rptadv_gpio_parallel_device,
    _action: *const rptadv_gpio_parallel_scheduled_inverting_pulse_action,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(15, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_set_binary_channel(
    _device: *mut rptadv_gpio_parallel_device,
    _channel: u8,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(16, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_program_rtx(
    _device: *mut rptadv_gpio_parallel_device,
    _rx_frequency_hz: u32,
    _tx_frequency_hz: u32,
    _transmitting: u32,
    _high_power: u32,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(17, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_clear_rtx_transmit(
    _device: *mut rptadv_gpio_parallel_device,
) -> rptadv_gpio_result {
    LAST_OPERATION.store(18, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_context_create(
    _arg1: *const rptadv_gpio_context_config,
    _arg2: *const rptadv_gpio_transport,
    _arg3: *mut *mut rptadv_gpio_context,
) -> i32 {
    LAST_OPERATION.store(19, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_context_get_port(
    _arg1: *const rptadv_gpio_context,
    _arg2: u64,
    _arg3: *mut *const rptadv_gpio_port,
) -> i32 {
    LAST_OPERATION.store(20, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_context_snapshot(
    _arg1: *const rptadv_gpio_context,
    _arg2: *mut rptadv_gpio_safety_snapshot,
) -> i32 {
    LAST_OPERATION.store(21, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_port_snapshot(
    _arg1: *const rptadv_gpio_port,
    _arg2: *mut rptadv_gpio_port_snapshot,
) -> i32 {
    LAST_OPERATION.store(22, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_capabilities(
    _arg1: *const rptadv_gpio_parallel_device,
    _arg2: *mut rptadv_gpio_port_capabilities,
) -> i32 {
    LAST_OPERATION.store(23, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_context_initialize(
    _arg1: *mut rptadv_gpio_context,
    _arg2: u64,
) -> i32 {
    LAST_OPERATION.store(24, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_port_ready(
    _arg1: *const rptadv_gpio_port,
    _arg2: u32,
) -> i32 {
    LAST_OPERATION.store(25, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_context_request_arm(
    _arg1: *mut rptadv_gpio_context,
    _arg2: u32,
    _arg3: u64,
) -> i32 {
    LAST_OPERATION.store(26, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_context_recover(
    _arg1: *mut rptadv_gpio_context,
    _arg2: u64,
) -> i32 {
    LAST_OPERATION.store(27, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_context_service(
    _arg1: *mut rptadv_gpio_context,
    _arg2: u64,
) -> i32 {
    LAST_OPERATION.store(28, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_port_publish(
    _arg1: *const rptadv_gpio_port,
    _arg2: *const rptadv_gpio_output_intent,
) -> i32 {
    LAST_OPERATION.store(29, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_port_retire(
    _arg1: *mut rptadv_gpio_context,
    _arg2: u64,
    _arg3: u32,
) -> i32 {
    LAST_OPERATION.store(30, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

unsafe extern "C" fn unsupported_gpio_parallel_close_outputs(
    _device: *mut rptadv_gpio_parallel_device,
    _outputs: u32,
) -> i32 {
    LAST_OPERATION.store(31, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -1
}

pub(super) fn gpio(capability: *const c_char) -> rptadv_gpio_adapter_descriptor {
    rptadv_gpio_adapter_descriptor {
        struct_size: size_of::<rptadv_gpio_adapter_descriptor>() as u32,
        abi_version: 1,
        capability_name: capability,
        context_destroy: None,
        context_disarm: None,
        parallel_close: Some(unsupported_parallel_close),
        device_probe: Some(probe),
        device_open: Some(gpio_open),
        device_publish_outputs: Some(gpio_publish),
        device_service: Some(gpio_service),
        device_get_inputs: Some(inputs),
        device_get_stats: Some(gpio_stats),
        device_close: Some(gpio_close),
        device_discover: Some(discover),
        device_read_eeprom: Some(eeprom),
        device_write_eeprom: Some(unsupported_gpio_device_write_eeprom),
        parallel_open: Some(unsupported_gpio_parallel_open),
        parallel_publish_outputs: Some(unsupported_gpio_parallel_publish_outputs),
        parallel_service: Some(unsupported_gpio_parallel_service),
        parallel_control_write_data: Some(unsupported_gpio_parallel_control_write_data),
        parallel_get_inputs: Some(unsupported_gpio_parallel_get_inputs),
        parallel_get_stats: Some(unsupported_gpio_parallel_get_stats),
        device_publish_inverting_pulse: Some(unsupported_gpio_device_publish_inverting_pulse),
        parallel_publish_inverting_pulse: Some(unsupported_gpio_parallel_publish_inverting_pulse),
        device_schedule_inverting_pulse: Some(gpio_schedule_inverting_pulse),
        parallel_schedule_inverting_pulse: Some(unsupported_gpio_parallel_schedule_inverting_pulse),
        parallel_set_binary_channel: Some(unsupported_gpio_parallel_set_binary_channel),
        parallel_program_rtx: Some(unsupported_gpio_parallel_program_rtx),
        parallel_clear_rtx_transmit: Some(unsupported_gpio_parallel_clear_rtx_transmit),
        context_create: Some(unsupported_gpio_context_create),
        context_get_port: Some(unsupported_gpio_context_get_port),
        context_snapshot: Some(unsupported_gpio_context_snapshot),
        port_snapshot: Some(unsupported_gpio_port_snapshot),
        device_capabilities: Some(capabilities),
        parallel_capabilities: Some(unsupported_gpio_parallel_capabilities),
        context_initialize: Some(unsupported_gpio_context_initialize),
        port_ready: Some(unsupported_gpio_port_ready),
        context_request_arm: Some(unsupported_gpio_context_request_arm),
        context_recover: Some(unsupported_gpio_context_recover),
        context_service: Some(unsupported_gpio_context_service),
        port_publish: Some(unsupported_gpio_port_publish),
        port_retire: Some(unsupported_gpio_port_retire),
        parallel_close_outputs: Some(unsupported_gpio_parallel_close_outputs),
    }
}

unsafe extern "C" fn unsupported_parallel_close(_: *mut rptadv_gpio_parallel_device) {
    LAST_OPERATION.store(32, Ordering::Release);
    UNEXPECTED.fetch_add(1, Ordering::Relaxed);
}
