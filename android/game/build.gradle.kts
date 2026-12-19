import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlin.jvm)
}

// scripts/android.sh writes the Kotlin bindings and the host Rust library
// here. Both stay out of Git, like the Swift ones.
val bindings = rootDir.resolve("../target/mobile/kotlin")
val hostLibrary = rootDir.resolve("../target/debug")

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    compilerOptions { jvmTarget = JvmTarget.JVM_17 }
    sourceSets.main { kotlin.srcDir(bindings) }
}

dependencies {
    // The app ships JNA as an AAR with the Android library inside. Keep the
    // plain jar off its classpath so the two never meet.
    compileOnly(libs.jna)
    testImplementation(libs.jna)
    testImplementation(kotlin("test"))
}

tasks.test {
    useJUnitPlatform()
    systemProperty("jna.library.path", hostLibrary.path)
    // JNA loads the Rust library. Newer Java asks to be told.
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    // A rebuilt Rust library must run the tests again.
    inputs.file(hostLibrary.resolve(System.mapLibraryName("roadwright_native")))
        .withPropertyName("hostLibrary").withPathSensitivity(PathSensitivity.NAME_ONLY)
}
