# JNI looks these up by name from librosty_ffi (crates/rosty_ffi/src/events.rs, jni_exports.rs).
-keep class dev.rosty.core.RustNative { *; }
-keepclassmembers class dev.rosty.core.RustEvents { public void onEvent(java.lang.String, byte[]); }
# (The AGP default rules already keep classes with native methods; these two lines make the contract explicit and keep onEvent,
# which no Kotlin code calls. check<Variant>R8Keeps and scripts/check-apk.sh prove both.)
