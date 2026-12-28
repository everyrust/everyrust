plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "com.everyrust.location"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
}

kotlin { jvmToolchain(21) }

dependencies {
    implementation(project(":everyrust-ui"))
    implementation("androidx.activity:activity-ktx:1.12.3")
    implementation("androidx.core:core:1.17.0")
    // Fused Location and the dialog to turn location on. Without Google Play services on the
    // device, the plugin uses the LocationManager of Android.
    implementation("com.google.android.gms:play-services-location:21.4.0")
}
