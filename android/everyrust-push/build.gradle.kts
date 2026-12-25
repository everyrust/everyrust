plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "com.everyrust.push"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
}

kotlin { jvmToolchain(21) }

dependencies {
    implementation(project(":everyrust-ui"))
    implementation(project(":everyrust-notifications"))
    implementation("com.google.firebase:firebase-messaging:26.0.3")
}
