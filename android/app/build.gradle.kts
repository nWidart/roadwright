plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.playroadwright"
    // Compose asks for 37.1 or later. Behaviour stays at 36, the level tested.
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        // The development ID, shared with iOS and the sign-in redirect.
        applicationId = "com.playroadwright.dev"
        minSdk = 28
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        // JNA ships more kinds of processor than the Rust library is built for.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }

    buildTypes {
        release {
            // Shrinking can break JNA without a build error, so it is on
            // from the first build. See proguard-rules.pro.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Sign with the debug key until the store release has its own,
            // so a release build can be tried on an emulator.
            signingConfig = signingConfigs.getByName("debug")
        }
        // Times Alderhaven on a phone. Optimised like a release, but not
        // shrunk, so that the benchmark can reach everything it measures.
        // It installs beside the other builds. See android/README.md.
        create("benchmark") {
            initWith(getByName("release"))
            isMinifyEnabled = false
            isShrinkResources = false
            applicationIdSuffix = ".benchmark"
            matchingFallbacks += "release"
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures { compose = true }

    // scripts/build-android.sh runs the full lint once. A release build
    // would otherwise run part of it again.
    lint { checkReleaseBuilds = false }

    // scripts/android.sh builds the Rust libraries here with cargo ndk.
    sourceSets["main"].jniLibs.srcDir(rootDir.resolve("../target/mobile/android/jniLibs"))
    // It also bakes the building art and the sounds here.
    sourceSets["main"].assets.srcDir(rootDir.resolve("../target/mobile/android/assets"))

    // The benchmark build runs the same files as the benchmark on this
    // machine. scripts/android.sh benchmark copies Alderhaven here.
    sourceSets["benchmark"].kotlin.srcDir("../game/src/benchmark/kotlin")
    sourceSets["benchmark"].assets.srcDir(rootDir.resolve("../target/mobile/android/benchmark"))

    // The web crate is also a shared library. The bridge already contains it.
    packaging { jniLibs { excludes += "**/libsim_wasm.so" } }
}

dependencies {
    implementation(project(":game"))
    implementation("${libs.jna.get()}@aar")
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.foundation)
    implementation(libs.activity.compose)
    // Window insets, bitmaps and canvas helpers for the map views.
    implementation(libs.core.ktx)
    // The view model that keeps the town through a turn of the phone.
    implementation(libs.lifecycle.viewmodel)
    // The session runs on the main thread, which this finds for coroutines.
    implementation(libs.coroutines.android)
}
