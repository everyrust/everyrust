import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "com.everyrust.examples.teashop"
    compileSdk = 36
    ndkVersion = "28.2.13676358"
    defaultConfig {
        applicationId = "com.everyrust.examples.teashop"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "1.0"
        // Add other ABIs here and in BuildRust.
        ndk { abiFilters += "arm64-v8a" }
        // Your key for Google Maps, from `-PMAPS_API_KEY=...` or `~/.gradle/gradle.properties`.
        // Without one, the map stays empty and the log says why.
        manifestPlaceholders["mapsApiKey"] = providers.gradleProperty("MAPS_API_KEY").getOrElse("")
    }
    buildFeatures { compose = true }
}

kotlin { jvmToolchain(21) }

dependencies {
    implementation(project(":everyrust-ui"))
    implementation(project(":everyrust-share"))
    implementation(project(":everyrust-photos"))
    implementation(project(":everyrust-device"))
    implementation(project(":everyrust-unlock"))
    implementation(project(":everyrust-notifications"))
    implementation(project(":everyrust-files"))
    implementation(project(":everyrust-maps"))
    implementation(project(":everyrust-scan"))
    implementation(project(":everyrust-sound"))
    implementation("androidx.activity:activity-compose:1.12.3")
}

/** Builds the Rust library. Cargo itself knows if there is anything to do. */
abstract class BuildRust : DefaultTask() {
    @get:Internal abstract val crate: DirectoryProperty
    @get:Internal abstract val target: DirectoryProperty
    @get:Internal abstract val ndk: DirectoryProperty
    @get:OutputDirectory abstract val libraries: DirectoryProperty
    @get:Inject abstract val exec: ExecOperations
    @get:Inject abstract val files: FileSystemOperations

    init {
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun build() {
        val triple = "aarch64-linux-android"
        val host = ndk.dir("toolchains/llvm/prebuilt").get().asFile.listFiles()!!.single { it.isDirectory }
        val cargo = File(System.getProperty("user.home"), ".cargo/bin/cargo")
        exec.exec {
            environment(
                "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER",
                host.resolve("bin/${triple}26-clang").path,
            )
            // Always optimised, because long lists are slow without it.
            commandLine(
                if (cargo.exists()) cargo.path else "cargo",
                "rustc", "--release", "--lib", "--crate-type", "cdylib",
                "--target", triple,
                "--manifest-path", crate.file("Cargo.toml").get().asFile.path,
                "--target-dir", target.get().asFile.path,
            )
        }
        files.sync {
            from(target.file("$triple/release/libtea_shop.so"))
            into(libraries.dir("arm64-v8a"))
        }
    }
}

androidComponents {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar(Char::uppercase)
        val task =
            tasks.register<BuildRust>("buildRust$name") {
                crate = layout.projectDirectory.dir("../../shared")
                target = layout.buildDirectory.dir("cargo")
                ndk = androidComponents.sdkComponents.ndkDirectory
            }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(task, BuildRust::libraries)
    }
}
