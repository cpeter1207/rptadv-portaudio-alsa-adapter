//! C5 count/lifetime replay through the actual adapter splitter and native SDK DSO.
//! No timing claims. The real graph-provider callback is the independent DSO receipt.
use super::*;
use std::ffi::{CStr, c_char};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[allow(warnings)]
mod abi {
    include!(env!("C5_NATIVE_ABI"));
}
#[path = "c5_split_hardware.rs"]
mod hardware;
use abi::*;

unsafe extern "C" {
    fn dlopen(path: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
    fn dladdr(address: *const c_void, info: *mut DlInfo) -> c_int;
}

#[repr(C)]
struct DlInfo {
    filename: *const c_char,
    base: *mut c_void,
    symbol: *const c_char,
    address: *mut c_void,
}
fn assert_loaded(address: usize, variable: &str) {
    let mut info = DlInfo {
        filename: ptr::null(),
        base: ptr::null_mut(),
        symbol: ptr::null(),
        address: ptr::null_mut(),
    };
    assert_ne!(unsafe { dladdr(address as *const c_void, &mut info) }, 0);
    let actual = unsafe { CStr::from_ptr(info.filename) }.to_str().unwrap();
    let expected = std::env::var(variable).unwrap();
    assert_eq!(
        std::fs::canonicalize(actual).unwrap(),
        std::fs::canonicalize(&expected).unwrap()
    );
    println!("C5_LOADED {variable}={actual}");
}

static SDK: AtomicUsize = AtomicUsize::new(0);
static GRAPH: AtomicUsize = AtomicUsize::new(0);
static READER: AtomicUsize = AtomicUsize::new(0);
static FINAL_GRAPH: AtomicUsize = AtomicUsize::new(0);
static STREAM: AtomicUsize = AtomicUsize::new(0);
static TX: AtomicUsize = AtomicUsize::new(0);
static TX_CONTEXT: AtomicUsize = AtomicUsize::new(0);
static TIMED_TX: AtomicUsize = AtomicUsize::new(0);
static CREATES: AtomicUsize = AtomicUsize::new(0);
static DESTROYS: AtomicUsize = AtomicUsize::new(0);
static ORDINARY: AtomicUsize = AtomicUsize::new(0);
static TIMED: AtomicUsize = AtomicUsize::new(0);
static ARMED: AtomicBool = AtomicBool::new(false);
static USE_TIMED: AtomicBool = AtomicBool::new(false);
static READS: AtomicUsize = AtomicUsize::new(0);
static OBSERVATIONS: AtomicUsize = AtomicUsize::new(0);
static GRAPH_OK: AtomicUsize = AtomicUsize::new(0);
static GRAPH_ATTEMPTS: AtomicUsize = AtomicUsize::new(0);
static TX_CALLS: AtomicUsize = AtomicUsize::new(0);
static MEDIA_CALLS: AtomicUsize = AtomicUsize::new(0);
static MEDIA_FRAMES: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];
static READ_NS: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static OBS_NS: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static RECORDS: AtomicUsize = AtomicUsize::new(0);
static BAD: AtomicBool = AtomicBool::new(false);
static FAIL_GRAPH: AtomicBool = AtomicBool::new(false);
static OMIT_RECORD: AtomicBool = AtomicBool::new(false);
static TX_FRAMES: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];
static GRAPH_FRAMES: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];
static OBS_FRAMES: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];
static RECORD_FRAMES: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];

fn receipt(counter: &AtomicUsize, frames: &[AtomicUsize; 16], count: u32) {
    let index = counter.fetch_add(1, Ordering::Relaxed);
    if let Some(slot) = frames.get(index) {
        slot.store(count as usize, Ordering::Relaxed);
    } else {
        BAD.store(true, Ordering::Relaxed);
    }
}

unsafe fn descriptor<T>(path: &str, symbol: &CStr) -> &'static T {
    let path = CString::new(path).unwrap();
    // Deliberate process-lifetime retention: this is not an unload proof.
    let handle = unsafe { dlopen(path.as_ptr(), 2) };
    if handle.is_null() {
        panic!("dlopen: {:?}", unsafe { CStr::from_ptr(dlerror()) });
    }
    let address = unsafe { dlsym(handle, symbol.as_ptr()) };
    assert!(!address.is_null(), "missing descriptor symbol {symbol:?}");
    let function: unsafe extern "C" fn() -> *const T = unsafe { std::mem::transmute(address) };
    unsafe { &*function() }
}

fn sdk() -> &'static UrpAstDescriptor {
    unsafe { &*(SDK.load(Ordering::Acquire) as *const UrpAstDescriptor) }
}
fn graph() -> &'static rptadv_ffmpeg_adapter_descriptor {
    unsafe { &*(GRAPH.load(Ordering::Acquire) as *const rptadv_ffmpeg_adapter_descriptor) }
}
unsafe extern "C" fn graph_create(
    config: *const rptadv_ffmpeg_graph_config,
    out: *mut *mut rptadv_ffmpeg_graph,
) -> i32 {
    let result = unsafe { graph().create.unwrap()(config, out) };
    if result == 0
        && unsafe { CStr::from_ptr((*config).filter_description) } == c"volume=1"
        && FINAL_GRAPH.swap(unsafe { *out } as usize, Ordering::AcqRel) != 0
    {
        BAD.store(true, Ordering::Release);
    }
    result
}
unsafe extern "C" fn graph_process(
    raw: *mut rptadv_ffmpeg_graph,
    input: *const f32,
    count: u32,
    output: *mut f32,
) -> i32 {
    let final_operation =
        ARMED.load(Ordering::Relaxed) && raw as usize == FINAL_GRAPH.load(Ordering::Relaxed);
    if final_operation {
        GRAPH_ATTEMPTS.fetch_add(1, Ordering::Relaxed);
        if FAIL_GRAPH.load(Ordering::Relaxed) {
            return -2;
        }
    }
    let result = unsafe { graph().process_block.unwrap()(raw, input, count, output) };
    if final_operation && result == 0 {
        receipt(&GRAPH_OK, &GRAPH_FRAMES, count);
    }
    result
}
extern "C" fn reader() -> u64 {
    let raw: unsafe extern "C" fn() -> u64 =
        unsafe { std::mem::transmute(READER.load(Ordering::Relaxed)) };
    let now = unsafe { raw() };
    if ARMED.load(Ordering::Relaxed) {
        let index = READS.fetch_add(1, Ordering::Relaxed);
        if let Some(slot) = READ_NS.get(index) {
            slot.store(now, Ordering::Relaxed);
        } else {
            BAD.store(true, Ordering::Relaxed);
        }
    }
    now
}
#[repr(C)]
struct Observation {
    size: u32,
    abi: u32,
    generation: u64,
    frames: u32,
    reserved: u32,
    retirement: u64,
    buffering: [u64; 8],
    flags: u32,
    domain: u32,
    now: u64,
}
#[repr(C)]
struct Binding {
    base: UrpProgrammeFenceBinding,
    observed: Option<unsafe extern "C" fn(*mut c_void, *const Observation) -> u32>,
}
unsafe extern "C" fn observe(context: *mut c_void, raw: *const Observation) -> u32 {
    let value = unsafe { &*raw };
    if context != ptr::from_ref(&OBSERVATIONS).cast_mut().cast()
        || STREAM.load(Ordering::Relaxed) == 0
        || value.size != 112
        || value.abi != 1
        || value.generation != 8
        || value.reserved != 0
        || value.flags != 1
        || value.domain != 1
        || value.now == 0
    {
        BAD.store(true, Ordering::Release);
    }
    if ARMED.load(Ordering::Relaxed) {
        let index = OBSERVATIONS.load(Ordering::Relaxed);
        receipt(&OBSERVATIONS, &OBS_FRAMES, value.frames);
        if let Some(slot) = OBS_NS.get(index) {
            slot.store(value.now, Ordering::Relaxed);
        }
        // Negative control omits one real split record without changing its processing.
        if !OMIT_RECORD.load(Ordering::Relaxed) || OBSERVATIONS.load(Ordering::Relaxed) != 2 {
            receipt(&RECORDS, &RECORD_FRAMES, value.frames);
        }
    }
    1
}
unsafe extern "C" fn tx(context: *mut c_void, output: *mut f32, frames: u32) -> i32 {
    if ARMED.load(Ordering::Relaxed) {
        receipt(&TX_CALLS, &TX_FRAMES, frames);
    }
    let original: unsafe extern "C" fn(*mut c_void, *mut f32, u32) -> i32 =
        unsafe { std::mem::transmute(TX.load(Ordering::Relaxed)) };
    unsafe { original(context, output, frames) }
}
unsafe extern "C" fn timed_tx(
    context: *mut c_void,
    output: *mut f32,
    frames: u32,
    timing: *const OutputTiming,
) -> i32 {
    if TIMED_TX.load(Ordering::Relaxed) != 0 {
        if ARMED.load(Ordering::Relaxed) {
            receipt(&TX_CALLS, &TX_FRAMES, frames);
        }
        let original: unsafe extern "C" fn(*mut c_void, *mut f32, u32, *const OutputTiming) -> i32 =
            unsafe { std::mem::transmute(TIMED_TX.load(Ordering::Relaxed)) };
        unsafe { original(context, output, frames, timing) }
    } else {
        unsafe { tx(context, output, frames) }
    }
}
unsafe extern "C" fn create(
    raw: *const rptadv_audio_stream_config,
    out: *mut *mut rptadv_audio_stream,
) -> i32 {
    ORDINARY.fetch_add(1, Ordering::Relaxed);
    let mut config = unsafe { raw.cast::<StreamConfig>().read() };
    TX.store(config.transmit_worker.unwrap() as usize, Ordering::Relaxed);
    TX_CONTEXT.store(config.transmit_worker_context as usize, Ordering::Relaxed);
    config.transmit_worker = Some(tx);
    // This SDK selects the ordinary descriptor entry. The second replay routes
    // that same SDK-owned stream through the existing private timed constructor;
    // it is not evidence that this SDK selects the optional timed entry itself.
    let result = if USE_TIMED.load(Ordering::Relaxed) {
        TIMED.fetch_add(1, Ordering::Relaxed);
        stream_create_with_output_timing_with_functions(
            &TEST_FUNCTIONS,
            &config,
            Some(timed_tx),
            out.cast(),
        )
    } else {
        stream_create_with_functions(&TEST_FUNCTIONS, &config, out.cast())
    };
    if result == 0 {
        CREATES.fetch_add(1, Ordering::Relaxed);
        STREAM.store(unsafe { *out } as usize, Ordering::Release);
    }
    result
}
unsafe extern "C" fn create_timed(
    raw: *const rptadv_audio_stream_config,
    worker: rptadv_audio_timed_transmit_worker,
    out: *mut *mut rptadv_audio_stream,
) -> i32 {
    let Some(worker) = worker else {
        return AUDIO_INVALID_ARGUMENT;
    };
    TIMED.fetch_add(1, Ordering::Relaxed);
    let config = unsafe { raw.cast::<StreamConfig>().read() };
    TIMED_TX.store(worker as usize, Ordering::Relaxed);
    let result = stream_create_with_output_timing_with_functions(
        &TEST_FUNCTIONS,
        &config,
        Some(timed_tx),
        out.cast(),
    );
    if result == 0 {
        CREATES.fetch_add(1, Ordering::Relaxed);
        STREAM.store(unsafe { *out } as usize, Ordering::Release);
    }
    result
}
unsafe extern "C" fn start(raw: *mut rptadv_audio_stream) -> i32 {
    stream_start(raw.cast())
}
unsafe extern "C" fn stop(raw: *mut rptadv_audio_stream) -> i32 {
    stream_stop(raw.cast())
}
unsafe extern "C" fn destroy(raw: *mut rptadv_audio_stream) {
    stream_destroy(raw.cast());
    // Invalidate every nonowning capture after synchronous destruction, before reset.
    FAKE_PORTAUDIO.with(|state| {
        let mut state = state.borrow_mut();
        state.callback = None;
        state.callback_context = ptr::null_mut();
        state.capture_callback = None;
        state.capture_context = ptr::null_mut();
    });
    STREAM.store(0, Ordering::Release);
    TX.store(0, Ordering::Release);
    TX_CONTEXT.store(0, Ordering::Release);
    TIMED_TX.store(0, Ordering::Release);
    DESTROYS.fetch_add(1, Ordering::Relaxed);
}
unsafe extern "C" fn stats(
    raw: *const rptadv_audio_stream,
    out: *mut rptadv_audio_stream_stats,
) -> i32 {
    stream_get_stats(raw.cast(), out.cast())
}
unsafe extern "C" fn timing(
    raw: *const rptadv_audio_stream,
    out: *mut rptadv_audio_stream_timing,
) -> i32 {
    stream_get_timing(raw.cast(), out.cast())
}
unsafe extern "C" fn unsupported_mixer(
    _: *const rptadv_audio_mixer_config,
    _: *mut *mut rptadv_audio_mixer,
) -> i32 {
    hardware::UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -3
}
unsafe extern "C" fn unsupported_resolve(
    _: *const rptadv_audio_usb_device_identity,
    _: *mut rptadv_audio_usb_device_selection,
) -> i32 {
    hardware::UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -3
}
unsafe extern "C" fn unsupported_alsa(
    _: *const c_char,
    _: u32,
    _: u32,
    _: *mut rptadv_audio_usb_device_selection,
) -> i32 {
    hardware::UNEXPECTED.fetch_add(1, Ordering::Relaxed);
    -3
}

fn audio_descriptor() -> &'static rptadv_audio_adapter_descriptor {
    Box::leak(Box::new(rptadv_audio_adapter_descriptor {
        struct_size: size_of::<rptadv_audio_adapter_descriptor>() as u32,
        abi_version: 2,
        capability_name: c"rptadv.portaudio-alsa-audio".as_ptr(),
        stream_create: Some(create),
        stream_start: Some(start),
        stream_stop: Some(stop),
        stream_destroy: Some(destroy),
        stream_get_stats: Some(stats),
        stream_get_timing: Some(timing),
        stream_create_with_output_timing: Some(create_timed),
        monotonic_now_ns: Some(reader),
        mixer_create: Some(unsupported_mixer),
        mixer_destroy: Some(hardware::mixer_destroy),
        mixer_get_range_centibels: Some(hardware::range),
        mixer_get_centibels: Some(hardware::get_i64),
        mixer_set_centibels: Some(hardware::set_i64),
        mixer_create_for_usb_interface: Some(hardware::mixer_create),
        mixer_get_range_steps: Some(hardware::range),
        mixer_get_steps: Some(hardware::get_i64),
        mixer_set_steps: Some(hardware::set_i64),
        mixer_get_normalized: Some(hardware::get),
        mixer_set_normalized: Some(hardware::set),
        mixer_get_switch: Some(hardware::get_switch),
        mixer_set_switch: Some(hardware::set_switch),
        usb_device_resolve: Some(unsupported_resolve),
        usb_device_select: Some(hardware::select),
        cm119_mixer_paths_resolve: Some(hardware::paths),
        alsa_device_resolve: Some(unsupported_alsa),
    }))
}
unsafe extern "C" fn receive(
    _: *mut c_void,
    _: *const UrpNativeReceiveMetadata,
    _: *mut f32,
    _: u32,
) -> i32 {
    0
}
unsafe extern "C" fn media(
    _: *mut c_void,
    samples: *mut f32,
    frames: u32,
    keyed: *mut u32,
    tone: *mut u32,
) -> i32 {
    if ARMED.load(Ordering::Relaxed) {
        receipt(&MEDIA_CALLS, &MEDIA_FRAMES, frames);
    }
    unsafe {
        std::slice::from_raw_parts_mut(samples, frames as usize).fill(0.25);
        *keyed = 1;
        *tone = 0;
    }
    0
}
struct Owner(*mut c_void);
impl Drop for Owner {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { sdk().native_destroy.unwrap()(self.0) };
            self.0 = ptr::null_mut();
        }
    }
}
impl Owner {
    fn invoke_result(&self, frames: usize) -> (i32, Vec<f32>) {
        assert!(!self.0.is_null());
        assert_ne!(STREAM.load(Ordering::Acquire), 0);
        let (callback, context) = FAKE_PORTAUDIO.with(|state| {
            let state = state.borrow();
            (
                state.callback.expect("live registered callback"),
                state.callback_context,
            )
        });
        let mut output = vec![f32::NAN; frames * 2];
        let result = unsafe {
            callback(
                ptr::null(),
                output.as_mut_ptr().cast(),
                frames as _,
                ptr::null(),
                0,
                context,
            )
        };
        (result, output)
    }
    fn invoke(&self, frames: usize) -> Vec<f32> {
        let (result, output) = self.invoke_result(frames);
        assert_eq!(result, ffi::PA_CONTINUE);
        output
    }
}

fn prepare(timed: bool) -> Owner {
    assert_eq!(
        size_of::<StreamConfig>(),
        size_of::<rptadv_audio_stream_config>()
    );
    reset_fake_functions();
    for counter in [
        &CREATES,
        &DESTROYS,
        &ORDINARY,
        &TIMED,
        &FINAL_GRAPH,
        &hardware::UNEXPECTED,
    ] {
        counter.store(0, Ordering::Relaxed);
    }
    BAD.store(false, Ordering::Relaxed);
    USE_TIMED.store(timed, Ordering::Relaxed);
    ARMED.store(false, Ordering::Relaxed);
    let native = unsafe {
        descriptor::<UrpAstDescriptor>(
            &std::env::var("C5_SDK").unwrap(),
            c"usbradioplus_product_descriptor_v1",
        )
    };
    SDK.store(native as *const _ as usize, Ordering::Release);
    let raw_graph = unsafe {
        descriptor::<rptadv_ffmpeg_adapter_descriptor>(
            &std::env::var("C5_GRAPH").unwrap(),
            c"rptadv_ffmpeg_adapter_descriptor",
        )
    };
    GRAPH.store(raw_graph as *const _ as usize, Ordering::Release);
    let raw_audio = unsafe {
        descriptor::<rptadv_audio_adapter_descriptor>(
            &std::env::var("C5_READER").unwrap(),
            c"rptadv_portaudio_alsa_adapter_descriptor",
        )
    };
    READER.store(
        raw_audio.monotonic_now_ns.unwrap() as usize,
        Ordering::Release,
    );
    let radio = unsafe {
        descriptor::<rptadv_radio_descriptor>(
            &std::env::var("C5_RADIO").unwrap(),
            c"rptadv_radio_descriptor",
        )
    };
    let mut wrapped_graph = *raw_graph;
    wrapped_graph.create = Some(graph_create);
    wrapped_graph.process_block = Some(graph_process);
    let wrapped_graph = Box::leak(Box::new(wrapped_graph));
    let gpio = Box::leak(Box::new(hardware::gpio(c"rptadv.cm119-hid-gpio".as_ptr())));
    let providers = UrpAstProviderManifest {
        struct_size: size_of::<UrpAstProviderManifest>() as u32,
        abi_version: 1,
        ffmpeg: ptr::from_ref(wrapped_graph).cast(),
        radio: ptr::from_ref(radio).cast(),
        audio: ptr::from_ref(audio_descriptor()).cast(),
        gpio: ptr::from_ref(gpio).cast(),
        rnnoise: ptr::null(),
        ring: ptr::null(),
        samplerate: ptr::null(),
    };
    let mut radio_config: rptadv_radio_session_config = unsafe { std::mem::zeroed() };
    radio_config.struct_size = size_of::<rptadv_radio_session_config>() as u32;
    radio_config.abi_version = 5;
    radio_config.generation_id = 8;
    radio_config.native_sample_rate_hz = 48_000;
    radio_config.interleaved_channels = 2;
    radio_config.maximum_receive_frame_count = 480;
    radio_config.maximum_transmit_frame_count = 480;
    radio_config.publication_interval_ms = 50;
    radio_config.receive_input_gain = 1.0;
    radio_config.receive.ctcss_decoder_gain = 1.0;
    radio_config.receive.vox_threshold = 1000;
    radio_config.receive.vox_hang_ms = 500;
    radio_config.qualification.advanced_transport = 1;
    radio_config.qualification.radio_duplex = 1;
    radio_config.transmit.output_a_route = 1;
    radio_config.transmit.output_a_tone_gain = 1.0;
    radio_config.transmit.output_b_tone_gain = 1.0;
    radio_config.speech.speech_threshold = 0.5;
    radio_config.speech.speech_onset_frames = 1;
    radio_config.speech.preprocess_flags = 6;
    radio_config.speech.bandpass_low_hz = 300.0;
    radio_config.speech.bandpass_high_hz = 3000.0;
    radio_config.speech.retention_ms = 160;
    let mut config: UrpNativeStationConfig = unsafe { std::mem::zeroed() };
    config.struct_size = size_of::<UrpNativeStationConfig>() as u32;
    config.abi_version = 4;
    config.radio = &radio_config;
    config.device_selection = 1;
    config.input_device_channels = 2;
    config.output_device_channels = 2;
    config.receive_graph = b"anull".as_ptr();
    config.receive_graph_length = 5;
    config.transmit_graph = b"volume=1".as_ptr();
    config.transmit_graph_length = 8;
    config.transmit_preemphasis_corner_hz = 300.0;
    config.receive_deemphasis_corner_hz = 300.0;
    let context = ptr::from_ref(&OBSERVATIONS).cast_mut().cast();
    let callbacks = UrpAstDirectCallbacks {
        struct_size: size_of::<UrpAstDirectCallbacks>() as u32,
        abi_version: 6,
        receive_context: context,
        receive: Some(receive),
        transmit_context: context,
        transmit: Some(media),
        accepted_abi_version: 0,
        metadata: None,
    };
    let args = UrpNativeCreateArgs {
        struct_size: size_of::<UrpNativeCreateArgs>() as u32,
        abi_version: 1,
        config: &config,
        providers: &providers,
        callbacks: &callbacks,
        generation_id: 8,
        maximum_frames: 480,
    };
    let mut owner = Owner(ptr::null_mut());
    let status = unsafe { native.native_create.unwrap()(&args, &mut owner.0) };
    assert_eq!(
        status,
        0,
        "native create, last fake operation {}",
        hardware::LAST_OPERATION.load(Ordering::Relaxed)
    );
    assert!(!owner.0.is_null());
    let mut binding = Binding {
        base: UrpProgrammeFenceBinding {
            struct_size: size_of::<Binding>() as u32,
            abi_version: 2,
            context,
            permit: None,
            accepted_abi_version: 0,
            reserved: 0,
        },
        observed: Some(observe),
    };
    assert_eq!(
        unsafe { native.native_programme_fence_bind.unwrap()(owner.0, &mut binding.base) },
        0
    );
    assert_eq!(binding.base.accepted_abi_version, 2);
    assert_eq!(unsafe { native.native_start.unwrap()(owner.0) }, 0);
    assert_eq!(CREATES.load(Ordering::Relaxed), 1);
    assert_eq!(ORDINARY.load(Ordering::Relaxed), 1);
    assert_eq!(TIMED.load(Ordering::Relaxed), usize::from(timed));
    assert_ne!(FINAL_GRAPH.load(Ordering::Relaxed), 0);
    // Inventory actual mapped shared objects after native preparation, not just ldd.
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
    let objects: std::collections::BTreeSet<_> = maps
        .lines()
        .filter_map(|line| line.split_whitespace().nth(5))
        .filter(|path| path.starts_with('/') && path.contains(".so"))
        .collect();
    for path in objects {
        println!("C5_MAPPED={path}");
    }
    assert_loaded(native.native_create.unwrap() as usize, "C5_SDK");
    assert_loaded(TX.load(Ordering::Acquire), "C5_SDK");
    assert_loaded(raw_graph.process_block.unwrap() as usize, "C5_GRAPH");
    assert_loaded(READER.load(Ordering::Acquire), "C5_READER");
    assert_loaded(radio.session_transmit.unwrap() as usize, "C5_RADIO");
    owner
}
fn reset_counts() {
    for counter in [
        &READS,
        &OBSERVATIONS,
        &GRAPH_OK,
        &GRAPH_ATTEMPTS,
        &TX_CALLS,
        &RECORDS,
        &MEDIA_CALLS,
    ] {
        counter.store(0, Ordering::Relaxed);
    }
    for sequence in [
        &TX_FRAMES,
        &GRAPH_FRAMES,
        &OBS_FRAMES,
        &RECORD_FRAMES,
        &MEDIA_FRAMES,
    ] {
        for slot in sequence {
            slot.store(0, Ordering::Relaxed);
        }
    }
    for sequence in [&READ_NS, &OBS_NS] {
        for slot in sequence {
            slot.store(0, Ordering::Relaxed);
        }
    }
    FAIL_GRAPH.store(false, Ordering::Relaxed);
    ARMED.store(true, Ordering::Release);
}
fn check_counts(expected: &[usize]) {
    for (name, counter, sequence) in [
        ("SDK TX", &TX_CALLS, &TX_FRAMES),
        ("native media", &MEDIA_CALLS, &MEDIA_FRAMES),
        ("successful final graph", &GRAPH_OK, &GRAPH_FRAMES),
        ("observation", &OBSERVATIONS, &OBS_FRAMES),
        ("record", &RECORDS, &RECORD_FRAMES),
    ] {
        assert_eq!(
            counter.load(Ordering::Relaxed),
            expected.len(),
            "missing {name}"
        );
        assert_eq!(
            sequence[..expected.len()]
                .iter()
                .map(|n| n.load(Ordering::Relaxed))
                .collect::<Vec<_>>(),
            expected,
            "{name} frames"
        );
    }
    assert_eq!(READS.load(Ordering::Relaxed), expected.len());
    assert_eq!(GRAPH_ATTEMPTS.load(Ordering::Relaxed), expected.len());
    for (index, frames) in expected.iter().enumerate() {
        let read = READ_NS[index].load(Ordering::Relaxed);
        let observed = OBS_NS[index].load(Ordering::Relaxed);
        assert_eq!(
            read, observed,
            "actual C1 result must reach same-render observation"
        );
        assert!(read > 0);
        println!(
            "C5_RECORD index={index} tx_frames={frames} graph_frames={frames} observation_frames={frames} read_ns={read} observed_ns={observed}"
        );
    }
    assert!(!BAD.load(Ordering::Relaxed));
}
fn assert_destroyed() {
    assert_eq!(DESTROYS.load(Ordering::Relaxed), 1);
    assert_eq!(STREAM.load(Ordering::Acquire), 0);
    assert_eq!(hardware::UNEXPECTED.load(Ordering::Relaxed), 0);
    FAKE_PORTAUDIO.with(|state| {
        let state = state.borrow();
        assert!(state.callback.is_none() && state.callback_context.is_null());
        assert!(state.capture_callback.is_none() && state.capture_context.is_null());
        assert_eq!(state.open_count, 2);
        assert_eq!(state.close_count, 2);
    });
}
#[test]
#[ignore = "external native SDK/graph/radio/C1 cohort; use maintained C5 splitter runner"]
fn stage_c5_native_split_counts() {
    let _guard = lock_fake();
    for timed in [false, true] {
        let owner = prepare(timed);
        reset_counts();
        OMIT_RECORD.store(
            std::env::var_os("C5_SPLIT_OMIT_RECORD").is_some(),
            Ordering::Relaxed,
        );
        let before = fake_stream_stats(STREAM.load(Ordering::Acquire) as *mut AudioStream);
        for (host, frames) in [480, 960, 1103].into_iter().enumerate() {
            let before = TX_CALLS.load(Ordering::Relaxed);
            let output = owner.invoke(frames);
            let after = TX_CALLS.load(Ordering::Relaxed);
            println!(
                "C5_HOST timed={timed} index={host} frames={frames} first_chunk={before} chunks={}",
                after - before
            );
            assert!(output.iter().all(|v| v.is_finite()));
            assert!(
                output
                    .chunks_exact(2)
                    .all(|p| (p[0] - 0.25).abs() < 0.00001 && p[1] == 0.0),
                "PCM"
            );
        }
        let after = fake_stream_stats(STREAM.load(Ordering::Acquire) as *mut AudioStream);
        let receipts = (
            after.callback_count - before.callback_count,
            after.callback_frame_count - before.callback_frame_count,
            after.oversized_callback_count - before.oversized_callback_count,
        );
        ARMED.store(false, Ordering::Release);
        drop(owner);
        assert_destroyed();
        assert_eq!(receipts, (3, 2543, 2));
        check_counts(&[480, 480, 480, 480, 480, 143]);
        println!(
            "C5_SPLIT timed={timed} hosts=3 frames=2543 oversize=2 chunks=480,480,480,480,480,143 tx=6 graph=6 observations=6 reader=6 records=6 destroys=1 physical=Unknown"
        );
    }
}

#[test]
#[ignore = "external native cohort; use maintained C5 splitter runner"]
fn stage_c5_native_split_failed_stop() {
    let _guard = lock_fake();
    let owner = prepare(false);
    reset_counts();
    OMIT_RECORD.store(false, Ordering::Relaxed);
    owner.invoke(960);
    FAKE_PORTAUDIO.with(|state| {
        let mut state = state.borrow_mut();
        state.stop_result = -1;
        state.abort_result = -1;
    });
    assert_ne!(unsafe { sdk().native_stop.unwrap()(owner.0) }, 0);
    assert_eq!(DESTROYS.load(Ordering::Relaxed), 0);
    assert_ne!(STREAM.load(Ordering::Acquire), 0);
    // Failed ordinary stop retains both contexts and the real native owner.
    owner.invoke(623);
    ARMED.store(false, Ordering::Release);
    drop(owner);
    assert_destroyed();
    check_counts(&[480, 480, 480, 143]);
    println!(
        "C5_FAILED_STOP retained=1 callbacks_after_failed_stop=1 chunks=480,480,480,143 destroys=1 captures=invalidated"
    );
}
#[test]
#[ignore = "external native cohort; use maintained C5 splitter runner"]
fn stage_c5_native_split_assertion_cleanup() {
    let _guard = lock_fake();
    let failure = std::panic::catch_unwind(|| {
        let owner = prepare(false);
        reset_counts();
        OMIT_RECORD.store(false, Ordering::Relaxed);
        owner.invoke(960);
        panic!("injected assertion after registered native callback");
    });
    ARMED.store(false, Ordering::Release);
    let payload = failure.expect_err("injected assertion must unwind");
    assert_eq!(
        payload.downcast_ref::<&str>(),
        Some(&"injected assertion after registered native callback")
    );
    assert_destroyed();
    check_counts(&[480, 480]);
    println!("C5_ASSERTION_CLEANUP sole_native_owner=1 destroys=1 captures=invalidated");
}
#[test]
#[ignore = "external native cohort; use maintained C5 splitter runner"]
fn stage_c5_native_split_failed_graph() {
    let _guard = lock_fake();
    let owner = prepare(false);
    reset_counts();
    OMIT_RECORD.store(false, Ordering::Relaxed);
    FAIL_GRAPH.store(true, Ordering::Relaxed);
    let (status, output) = owner.invoke_result(960);
    ARMED.store(false, Ordering::Release);
    drop(owner);
    assert_destroyed();
    assert_eq!(status, ffi::PA_ABORT);
    assert!(output.iter().all(|v| *v == 0.0));
    assert_eq!(TX_CALLS.load(Ordering::Relaxed), 1);
    assert_eq!(GRAPH_ATTEMPTS.load(Ordering::Relaxed), 1);
    assert_eq!(MEDIA_CALLS.load(Ordering::Relaxed), 1);
    assert_eq!(GRAPH_OK.load(Ordering::Relaxed), 0);
    assert_eq!(OBSERVATIONS.load(Ordering::Relaxed), 0);
    assert_eq!(READS.load(Ordering::Relaxed), 0);
    assert_eq!(RECORDS.load(Ordering::Relaxed), 0);
    println!(
        "C5_FAILED_GRAPH attempts=1 success=0 observations=0 reader=0 records=0 skipped_tail=480 destroys=1"
    );
}
