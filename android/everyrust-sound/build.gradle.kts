plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "com.everyrust.sound"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
    buildFeatures { compose = true }
}

kotlin { jvmToolchain(21) }

dependencies {
    implementation(project(":everyrust-ui"))
    implementation("androidx.activity:activity-ktx:1.12.3")
    implementation("androidx.core:core:1.17.0")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.runtime:runtime-retain")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.10.0")
    // The same player as the video of everyrust-ui, with its Material 3 parts.
    implementation("androidx.media3:media3-exoplayer:1.11.2")
    implementation("androidx.media3:media3-ui-compose-material3:1.11.2")
}
