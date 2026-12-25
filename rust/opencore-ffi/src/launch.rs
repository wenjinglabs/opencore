//! Launch-plan and instance JNI entry points.

use std::path::Path;

use jni::objects::{JObject, JString};
use jni::sys::jobjectArray;
use jni::JNIEnv;
use opencore_engine::{
    compile_launch_plan, prepare_launch, InstanceScanner, LaunchInputs, LaunchPrepareRequest,
};

use crate::encode::{encode_instance, encode_plan};
use crate::jni_util::{jstring_arg, to_string_array};

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeCompileLaunchPlan<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    input_json: JString<'local>,
) -> jobjectArray {
    let input = match jstring_arg(&mut env, &input_json) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let result: Result<Vec<String>, String> = (|| {
        let inputs: LaunchInputs = serde_json::from_str(&input).map_err(|err| err.to_string())?;
        let plan = compile_launch_plan(&inputs).map_err(|err| err.to_string())?;
        Ok(encode_plan(&plan))
    })();
    match result {
        Ok(values) => to_string_array(&mut env, &values),
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativePrepareLaunch<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    request_json: JString<'local>,
) -> jobjectArray {
    let input = match jstring_arg(&mut env, &request_json) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let result = (|| -> Result<Vec<String>, String> {
        let request: LaunchPrepareRequest =
            serde_json::from_str(&input).map_err(|err| err.to_string())?;
        let plan = prepare_launch(&request).map_err(|err| err.to_string())?;
        Ok(encode_plan(&plan))
    })();
    match result {
        Ok(values) => to_string_array(&mut env, &values),
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeScanInstances<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    root: JString<'local>,
) -> jobjectArray {
    let root = match jstring_arg(&mut env, &root) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let scanner = InstanceScanner::new(root);
    match scanner.scan() {
        Ok(instances) => {
            let values: Vec<String> = instances.iter().map(encode_instance).collect();
            to_string_array(&mut env, &values)
        }
        Err(err) => {
            let _ = env.throw_new("java/lang/RuntimeException", err.to_string());
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeInstanceJars<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    instance_dir: JString<'local>,
) -> jobjectArray {
    let instance_dir = match jstring_arg(&mut env, &instance_dir) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let scanner = InstanceScanner::new(Path::new(&instance_dir));
    let values = scanner.scan_instance_jars(&instance_dir);
    to_string_array(&mut env, &values)
}
