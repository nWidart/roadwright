import com.android.build.api.variant.HostTestBuilder

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

// Only the store pipeline sets these together. It signs the bundle outside Gradle.
val storeCode = providers.gradleProperty("storeCode").orNull?.toInt()
val storeVersion = providers.gradleProperty("storeVersion").orNull
require((storeCode == null) == (storeVersion == null))
require(storeCode == null || storeCode in 1..2_100_000_000)

android {
    namespace = "com.playroadwright"
    // Compose asks for 37.1 or later. Behaviour stays at 36, the level tested.
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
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
            // Keep local release APKs installable on an emulator.
            if (storeCode == null) signingConfig = signingConfigs.getByName("debug")
        }
        // Times Alderhaven on a phone. Built and shrunk exactly like a
        // release, so the phone runs the code players get. It installs
        // beside the other builds. See android/README.md.
        create("benchmark") {
            initWith(getByName("release"))
            signingConfig = signingConfigs.getByName("debug")
            applicationIdSuffix = ".benchmark"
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

    // The screenshot tests start the real activity, which reads the starter
    // town and the building art from the assets.
    testOptions { unitTests { isIncludeAndroidResources = true } }
}

// The screenshots need one build type. Skip the release one.
androidComponents {
    onVariants(selector().withBuildType("release")) { variant ->
        if (storeCode != null) {
            variant.applicationId.set("com.playroadwright.android")
            variant.outputs.forEach {
                it.versionCode.set(storeCode)
                it.versionName.set(storeVersion)
            }
        }
    }

    beforeVariants(selector().withBuildType("release")) {
        it.hostTests[HostTestBuilder.UNIT_TEST_TYPE]?.enable = false
    }
}

// Pictures of the app, drawn on this machine by Robolectric with the real
// Android graphics code. The host Rust library supplies the town, as in
// the game tests. scripts/android-shots.sh runs them. See android/README.md.
val hostLibrary = rootDir.resolve("../target/debug")
val shots = rootDir.resolve("../target/mobile/android/shots")
val playtests = rootDir.resolve("../app/src/towns/playtests")
val assets = rootDir.resolve("../target/mobile/android/assets")
val targetSdk = android.defaultConfig.targetSdk

tasks.withType<Test>().configureEach {
    // As in the game module: name the test that failed under --quiet.
    testLogging.quiet.events("failed")
    systemProperty("jna.library.path", hostLibrary.path)
    // The tests say what to run when these are missing.
    systemProperty("roadwright.hostLibrary", hostLibrary.resolve(System.mapLibraryName("roadwright_native")).path)
    systemProperty("roadwright.assets", assets.path)
    // Robolectric must draw as the SDK the app targets. The tests check it.
    systemProperty("roadwright.targetSdk", targetSdk.toString())
    // JNA loads the Rust library. Newer Java asks to be told.
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    // Draw with Android's own graphics code, and through its hardware
    // renderer so that shadows show.
    systemProperty("robolectric.graphicsMode", "NATIVE")
    systemProperty("robolectric.pixelCopyRenderMode", "hardware")
    // Robolectric downloads Android itself, to Maven's usual folder. Name
    // the folder: Robolectric reads ~/.m2/settings.xml but does not expand
    // the ${user.home} that such a file often holds.
    systemProperty("maven.repo.local", "${System.getProperty("user.home")}/.m2/repository")
    // Write every picture. Nothing compares them yet.
    systemProperty("roborazzi.test.record", "true")
    systemProperty("roadwright.shots", shots.path)
    // Start with an empty folder, so that a picture that is no longer
    // taken cannot linger and two pictures of one name are caught.
    val folder = shots
    doFirst { folder.deleteRecursively() }
    systemProperty("roadwright.playtests", playtests.path)
    // The pictures are the output, and Gradle does not track them. Take
    // them again on every run, never from the build cache.
    outputs.upToDateWhen { false }
    outputs.cacheIf { false }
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
    // The hinge of a foldable, which the floating controls keep clear of.
    implementation(libs.window)
    // The session runs on the main thread, which this finds for coroutines.
    implementation(libs.coroutines.android)

    // The screenshot tests. JNA's jar holds the library for this machine,
    // which the AAR does not.
    testImplementation(libs.jna)
    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    // A fake fold for the pictures of a half-open foldable.
    testImplementation(libs.window.testing)
}
