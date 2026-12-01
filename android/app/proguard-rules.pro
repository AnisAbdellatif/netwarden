# JNA reflection and native library loading
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
# JNA references java.awt desktop types not present on Android
-dontwarn java.awt.**

# UniFFI generated Kotlin bindings and callback interfaces
-keep class uniffi.** { *; }
