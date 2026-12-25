plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "com.everyrust.ui"
    compileSdk = 36
    defaultConfig {
        minSdk = 26
        consumerProguardFiles("consumer-rules.pro")
    }
    buildFeatures { compose = true }
    testOptions {
        unitTests.isReturnDefaultValues = true
        unitTests.all {
            // The Rust and Swift tests use the same files.
            it.systemProperty(
                "fixtures",
                file("../../swift/EveryrustUI/Tests/EveryrustUITests/Fixtures").path,
            )
        }
    }
}

kotlin { jvmToolchain(21) }

dependencies {
    api(platform("androidx.compose:compose-bom:2026.01.01"))
    api("androidx.compose.ui:ui")
    // Plugins open screens of the platform with it.
    api("androidx.activity:activity-compose:1.12.3")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.runtime:runtime-retain")
    implementation("androidx.compose.material3:material3-adaptive-navigation-suite")
    implementation("androidx.compose.material:material-icons-core:1.7.8")
    implementation("androidx.media3:media3-exoplayer:1.11.2")
    implementation("androidx.media3:media3-ui-compose-material3:1.11.2")
    implementation("androidx.startup:startup-runtime:1.1.1")
    implementation("androidx.sqlite:sqlite-bundled:2.7.1")
    implementation("androidx.navigation3:navigation3-ui:1.0.0")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("io.coil-kt.coil3:coil-compose:3.3.0")
    implementation("io.coil-kt.coil3:coil-network-okhttp:3.3.0")
    // Plugins write their own types with it.
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.9.0")
    // The same SQLite for the computer that runs the tests.
    testImplementation("androidx.sqlite:sqlite-bundled-jvm:2.7.1")
    testImplementation("junit:junit:4.13.2")
    testImplementation("com.squareup.okhttp3:mockwebserver:4.12.0")
}
