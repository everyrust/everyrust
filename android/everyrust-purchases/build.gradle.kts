plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "com.everyrust.purchases"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
}

kotlin { jvmToolchain(21) }

dependencies {
    implementation(project(":everyrust-ui"))
    // Google Play Billing, with its functions that wait. The sheet to pay is the one of Google Play.
    implementation("com.android.billingclient:billing-ktx:9.2.1")
}
