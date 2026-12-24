package com.everyrust.example.weather.ui.onboard

import com.everyrust.example.weather.OnboardReason

data class OnboardUiState(
    val reason: OnboardReason,
    val apiKey: String,
    val canSubmit: Boolean,
    val isSaving: Boolean,
)
