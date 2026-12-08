use std::ffi::c_void;

use jni_sys::{JNIEnv, JavaVM, jclass, jobject};

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_rsxox_engine_RsSynthAndroid_initContext(
    env: *mut JNIEnv,
    _class: jclass,
    context: jobject,
) {
    unsafe {
        let mut vm: *mut JavaVM = std::ptr::null_mut();
        ((**env).GetJavaVM.unwrap())(env, &mut vm);
        let context = ((**env).NewGlobalRef.unwrap())(env, context);
        ndk_context::initialize_android_context(vm as *mut c_void, context as *mut c_void);
    }
}
