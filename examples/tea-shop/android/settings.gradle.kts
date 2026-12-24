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

rootProject.name = "TeaShop"

include(":app", ":everyrust-ui", ":everyrust-share")

project(":everyrust-ui").projectDir = file("../../../android/everyrust-ui")

project(":everyrust-share").projectDir = file("../../../android/everyrust-share")
