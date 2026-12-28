plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "com.everyrust.background"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
}

kotlin { jvmToolchain(21) }

dependencies {
    implementation(project(":everyrust-ui"))
    implementation("androidx.work:work-runtime:2.12.0")
}
