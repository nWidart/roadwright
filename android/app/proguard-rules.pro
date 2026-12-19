# JNA finds the Rust functions, structures and callbacks by name at run time.
# Renaming or removing any of them fails only when the game starts.
-keep class com.sun.jna.** { *; }
-keep class uniffi.roadwright_native.** { *; }
# JNA mentions desktop windows that Android does not have.
-dontwarn java.awt.**
