plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "com.everyrust.maps"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
    buildFeatures { compose = true }
}

kotlin { jvmToolchain(21) }

dependencies {
    implementation(project(":everyrust-ui"))
    implementation("androidx.compose.foundation:foundation")
    // Google's map for Compose. It brings Google Play services, and the app gives it a key.
    // 8.2.2 is the last one that builds with compileSdk 36.
    implementation("com.google.maps.android:maps-compose:8.2.2")
}
