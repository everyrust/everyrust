pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "OfflineShop"

include(":app", ":everyrust-ui", ":everyrust-background")

project(":everyrust-ui").projectDir = file("../../../android/everyrust-ui")
project(":everyrust-background").projectDir = file("../../../android/everyrust-background")
