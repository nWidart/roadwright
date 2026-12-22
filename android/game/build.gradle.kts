import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.serialization)
}

// scripts/android.sh writes the Kotlin bindings and the host Rust library
// here. Both stay out of Git, like the Swift ones.
val bindings = rootDir.resolve("../target/mobile/kotlin")
val hostLibrary = rootDir.resolve("../target/debug")
// It also bakes the building art here, which the tests read.
val assets = rootDir.resolve("../target/mobile/android/assets")
// And it has the web game write a town for the tests, and read back what
// they save.
val webTown = rootDir.resolve("../target/mobile/android/Placed.json")
val roundTrip = rootDir.resolve("../target/mobile/android/roundtrip")

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

// The benchmark runs Alderhaven through the real session, outside the
// tests. Its own folder is plain Kotlin that the app also builds for a
// phone. Only `host` needs this JVM.
val benchmark: SourceSet = sourceSets.create("benchmark")
configurations[benchmark.implementationConfigurationName].extendsFrom(configurations.implementation.get())

kotlin {
    compilerOptions { jvmTarget = JvmTarget.JVM_17 }
    sourceSets.main { kotlin.srcDir(bindings) }
    sourceSets.named("benchmark") { kotlin.srcDir("src/benchmark/host") }
    target.compilations.named("benchmark") { associateWith(target.compilations.getByName("main")) }
}

dependencies {
    // Session keeps what the screen shows in Compose state. The runtime
    // alone needs no Android.
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.runtime)
    implementation(libs.coroutines.core)
    implementation(libs.serialization.json)
    // The app ships JNA as an AAR with the Android library inside. Keep the
    // plain jar off its classpath so the two never meet.
    compileOnly(libs.jna)
    testImplementation(libs.jna)
    "benchmarkImplementation"(libs.jna)
    testImplementation(kotlin("test"))
    // So the tests run the map benchmark's fixed-input checks in CI.
    testImplementation(benchmark.output)
}

// The scripts run Gradle with --quiet, which leaves out which test failed.
// The log of a CI run is all that is left of it, so name the test and say why.
tasks.withType<Test>().configureEach {
    testLogging.quiet.events("failed")
}

tasks.test {
    useJUnitPlatform()
    systemProperty("jna.library.path", hostLibrary.path)
    // JNA loads the Rust library. Newer Java asks to be told.
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    systemProperty("roadwright.town", webTown.path)
    systemProperty("roadwright.output", roundTrip.resolve("Edited.json").path)
    inputs.file(webTown).withPropertyName("webTown").withPathSensitivity(PathSensitivity.NONE)
    outputs.dir(roundTrip).withPropertyName("roundTrip")
    // A rebuilt Rust library must run the tests again.
    inputs.file(hostLibrary.resolve(System.mapLibraryName("roadwright_native")))
        .withPropertyName("hostLibrary").withPathSensitivity(PathSensitivity.NAME_ONLY)
    systemProperty("roadwright.assets", assets.path)
    // So must newly baked art.
    inputs.dir(assets.resolve("MapArt"))
        .withPropertyName("lots").withPathSensitivity(PathSensitivity.NAME_ONLY)
    // The grown towns of the web game's playtests.
    val playtests = rootDir.resolve("../app/src/towns/playtests")
    systemProperty("roadwright.playtests", playtests.path)
    inputs.dir(playtests).withPropertyName("playtests").withPathSensitivity(PathSensitivity.NAME_ONLY)
}

// scripts/interop.sh takes towns through the app with InteropCheck. It
// names a folder of towns, where to write them and how many ticks to
// play. The hop runs every time, never from the cache, and leaves the
// history of `test` alone.
tasks.register<Test>("interop") {
    description = "Takes a folder of town files through the app's Import and Export."
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform()
    filter { includeTestsMatching("com.playroadwright.game.InteropCheck") }
    systemProperty("jna.library.path", hostLibrary.path)
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    systemProperty("roadwright.interop.input", providers.gradleProperty("interopInput").get())
    systemProperty("roadwright.interop.output", providers.gradleProperty("interopOutput").get())
    systemProperty("roadwright.interop.ticks", providers.gradleProperty("interopTicks").get())
    outputs.upToDateWhen { false }
    outputs.cacheIf { false }
}

// scripts/android.sh benchmark builds the optimised Rust library first and
// passes the town and the file for the samples as Gradle properties.
// Unlike --args, they keep a path with spaces in one piece.
tasks.register<JavaExec>("benchmark") {
    description = "Plays Alderhaven at each speed on this machine against optimised Rust."
    classpath = benchmark.runtimeClasspath
    mainClass = "com.playroadwright.benchmark.HostKt"
    systemProperty("jna.library.path", rootDir.resolve("../target/release").path)
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    val town = providers.gradleProperty("benchmarkTown")
    val results = providers.gradleProperty("benchmarkResults")
    argumentProviders += CommandLineArgumentProvider { listOf(town.get(), results.get()) }
}
