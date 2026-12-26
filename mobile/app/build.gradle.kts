import org.gradle.process.ExecOperations
import javax.inject.Inject

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

// Updated by release-please on each release PR.
val appVersionName = "0.29.0" // x-release-please-version

// MAJOR.MINOR.PATCH -> MAJOR * 1_000_000 + MINOR * 1_000 + PATCH, so every release installs over the previous one.
val appVersionCode = appVersionName
    .substringBefore("-")
    .split(".")
    .map(String::toInt)
    .let { (major, minor, patch) -> major * 1_000_000 + minor * 1_000 + patch }
    .coerceAtLeast(1)

// The ABIs of the APKs. -PsomeEmulator=true adds the one of emulators.
val appAbis = listOfNotNull(
    "armeabi-v7a",
    "arm64-v8a",
    "x86_64".takeIf { providers.gradleProperty("someEmulator").orNull.toBoolean() },
).let { all ->
    // Android Studio names those of the device it builds for, the best one first.
    val device = providers.gradleProperty("android.injected.build.abi").orNull?.split(",")
    device?.firstOrNull { it in all }?.let(::listOf) ?: all
}

// The texts both apps have.
val i18n = "../../i18n"

android {
    namespace = "dev.odest.some"
    // Builds the C part of the shared core.
    ndkVersion = "29.0.13113456"
    compileSdk {
        version = release(37) {
            minorApiLevel = 2
        }
    }

    defaultConfig {
        applicationId = "dev.odest.some"
        minSdk = 26
        targetSdk = 37
        versionCode = appVersionCode
        versionName = appVersionName

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    // The release key lives outside the repo; its path and passwords come from
    // ~/.gradle/gradle.properties. Without them the release build is left unsigned.
    val releaseStoreFile = providers.gradleProperty("someReleaseStoreFile").orNull
    signingConfigs {
        if (releaseStoreFile != null) {
            create("release") {
                storeFile = file(releaseStoreFile)
                storePassword = providers.gradleProperty("someReleaseStorePassword").get()
                keyAlias = providers.gradleProperty("someReleaseKeyAlias").get()
                keyPassword = providers.gradleProperty("someReleaseKeyPassword").get()
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release")
            // Keep rules are in src/main/keepRules.
            optimization {
                enable = true
            }
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
    buildFeatures {
        compose = true
    }
    sourceSets {
        named("main") {
            // The texts that the desktop app has too. The ones only this app has are in its own folder.
            res.directories += i18n
        }
        named("androidTest") {
            // The short films that the core is tested with
            assets.directories += file("../../core/tests/data").path
        }
    }
    splits {
        // One APK per ABI instead of a universal one.
        abi {
            isEnable = true
            reset()
            include(*appAbis.toTypedArray())
            isUniversalApk = false
        }
    }
    androidResources {
        // The app's languages: English, and those the texts are translated into. Libraries' other
        // translations are left out, so the system's app language list offers only these.
        localeFilters += "en"
        localeFilters += file(i18n).list().orEmpty()
            .filter { it.startsWith("values-") }
            .map { it.removePrefix("values-") }
        // Lists them for the per-app language setting; the default one is in resources.properties.
        generateLocaleConfig = true
    }
}

dependencies {
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.compose.material3)
    // Window size classes, to adapt layouts to the window's width.
    implementation(libs.androidx.material3.adaptive)
    // Switches between the navigation bar and the navigation rail as the window widens.
    implementation(libs.androidx.material3.navigation.suite)
    implementation(libs.androidx.compose.material.icons.extended)
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.coil.compose)
    implementation(libs.coil.network.okhttp)
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.datastore.preferences)
    // The home screen widgets.
    implementation(libs.androidx.glance.appwidget)
    implementation(libs.androidx.glance.material3)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.viewmodel.navigation3)
    implementation(libs.androidx.media3.common.ktx)
    implementation(libs.androidx.media3.exoplayer)
    implementation(libs.androidx.media3.exoplayer.hls)
    implementation(libs.androidx.media3.session)
    implementation(libs.androidx.media3.ui.compose.material3)
    implementation(libs.androidx.navigation3.runtime)
    implementation(libs.androidx.navigation3.ui)
    implementation(libs.androidx.work.runtime.ktx)
    // Calls the shared core.
    implementation(libs.jna) { artifact { type = "aar" } }
    implementation(libs.kotlinx.serialization.core)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.okhttp)
    testImplementation(libs.junit)
    androidTestImplementation(platform(libs.androidx.compose.bom))
    androidTestImplementation(libs.androidx.compose.ui.test.junit4)
    androidTestImplementation(libs.androidx.espresso.core)
    androidTestImplementation(libs.androidx.junit)
    debugImplementation(libs.androidx.compose.ui.test.manifest)
    debugImplementation(libs.androidx.compose.ui.tooling)
}

/** Builds mobile/bridge, and the shared core with it, for each of [abis]. */
abstract class BuildBridge : DefaultTask() {
    @get:Input
    abstract val abis: ListProperty<String>

    @get:Input
    abstract val minSdk: Property<Int>

    @get:Internal
    abstract val crate: DirectoryProperty

    @get:Internal
    abstract val targetDir: DirectoryProperty

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:OutputDirectory
    abstract val libraries: DirectoryProperty

    @get:Inject
    abstract val exec: ExecOperations

    @get:Inject
    abstract val files: FileSystemOperations

    @TaskAction
    fun build() {
        val isWindows = System.getProperty("os.name").startsWith("Windows")
        val host = if (isWindows) "windows" else if (System.getProperty("os.name").startsWith("Mac")) "darwin" else "linux"
        val tools = ndk.get().dir("toolchains/llvm/prebuilt/$host-x86_64/bin").asFile
        val targets = abis.get().associateWith { abi ->
            when (abi) {
                "arm64-v8a" -> "aarch64-linux-android"
                "armeabi-v7a" -> "armv7-linux-androideabi"
                "x86_64" -> "x86_64-linux-android"
                else -> throw GradleException("No Rust target for $abi")
            }
        }
        exec.exec {
            workingDir = crate.get().asFile
            commandLine(listOf("cargo", "build", "--release", "--locked", "--target-dir", targetDir.get().asFile.path))
            targets.values.forEach { target ->
                args("--target", target)
                // The NDK names its 32-bit ARM compiler after a later architecture than Rust does.
                val clang = target.replace("armv7-", "armv7a-") + minSdk.get() + "-clang"
                val suffix = if (isWindows) ".cmd" else ""
                val name = target.replace('-', '_')
                environment("CC_$name", tools.resolve("$clang$suffix").path)
                environment("CXX_$name", tools.resolve("$clang++$suffix").path)
                environment("AR_$name", tools.resolve(if (isWindows) "llvm-ar.exe" else "llvm-ar").path)
                environment("CARGO_TARGET_${name.uppercase()}_LINKER", tools.resolve("$clang$suffix").path)
                // Newer devices have memory pages of 16 KB.
                environment("CARGO_TARGET_${name.uppercase()}_RUSTFLAGS", "-C link-arg=-Wl,-z,max-page-size=16384")
            }
        }
        files.sync {
            into(libraries)
            targets.forEach { (abi, target) ->
                from(targetDir.file("$target/release/libsome_bridge.so")) { into(abi) }
            }
        }
    }
}

/** Writes the Kotlin side of the bridge from what its library says about itself. */
@CacheableTask
abstract class GenerateBridgeKotlin : DefaultTask() {
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val libraries: DirectoryProperty

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val config: RegularFileProperty

    @get:Internal
    abstract val crate: DirectoryProperty

    @get:Internal
    abstract val targetDir: DirectoryProperty

    @get:OutputDirectory
    abstract val sources: DirectoryProperty

    @get:Inject
    abstract val exec: ExecOperations

    @TaskAction
    fun generate() {
        // Every ABI's says the same.
        val library = libraries.get().asFileTree.files.first()
        exec.exec {
            workingDir = crate.get().asFile
            commandLine("cargo", "run", "--quiet", "--locked", "--package", "bindgen", "--target-dir", targetDir.get().asFile.path)
            args("--", "generate", "--language", "kotlin", "--no-format")
            args("--config", config.get().asFile.path, "--out-dir", sources.get().asFile.path, library.path)
        }
    }
}

val bridge = rootProject.layout.projectDirectory.dir("bridge")
val bridgeTarget = rootProject.layout.buildDirectory.dir("rust")

val buildBridge = tasks.register<BuildBridge>("buildBridge") {
    description = "Builds the shared core for Android."
    abis = appAbis
    minSdk = android.defaultConfig.minSdk
    crate = bridge
    targetDir = bridgeTarget
    ndk = androidComponents.sdkComponents.ndkDirectory
    // Cargo knows best whether anything changed.
    outputs.upToDateWhen { false }
}

val generateBridgeKotlin = tasks.register<GenerateBridgeKotlin>("generateBridgeKotlin") {
    description = "Writes the Kotlin side of the shared core."
    libraries = buildBridge.flatMap { it.libraries }
    config = bridge.file("bindgen.toml")
    crate = bridge
    targetDir = bridgeTarget
}

androidComponents {
    onVariants { variant ->
        variant.sources.jniLibs?.addGeneratedSourceDirectory(buildBridge, BuildBridge::libraries)
        variant.sources.kotlin?.addGeneratedSourceDirectory(generateBridgeKotlin, GenerateBridgeKotlin::sources)
    }
}
