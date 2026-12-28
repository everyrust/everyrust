plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "com.everyrust.scan"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
}

kotlin { jvmToolchain(21) }

dependencies {
    implementation(project(":everyrust-ui"))
    // Google's code scanner, a screen of Google Play services. The app needs no camera permission.
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    // To check for Google Play services, and to download the scanner the first time.
    implementation("com.google.android.gms:play-services-base:18.11.1")
}
