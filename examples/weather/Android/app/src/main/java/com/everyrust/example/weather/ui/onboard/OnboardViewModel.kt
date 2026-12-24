package com.everyrust.example.weather.ui.onboard

import androidx.lifecycle.viewModelScope
import com.everyrust.example.weather.Event
import com.everyrust.example.weather.OnboardEvent
import com.everyrust.example.weather.OnboardReason
import com.everyrust.example.weather.OnboardStateViewModel
import com.everyrust.example.weather.core.Core
import com.everyrust.example.weather.utils.stateInWhileSubscribed
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.map
import javax.inject.Inject

@HiltViewModel
class OnboardViewModel
    @Inject
    constructor(
        private val core: Core,
    ) : androidx.lifecycle.ViewModel() {

    private val initialState = OnboardUiState(
        reason = OnboardReason.WELCOME,
        apiKey = "",
        canSubmit = false,
        isSaving = false,
    )

    val state: StateFlow<OnboardUiState> = core.onboardViewModel()
        .map { onboard ->
            when (val s = onboard.state) {
                is OnboardStateViewModel.Input -> OnboardUiState(
                    reason = onboard.reason,
                    apiKey = s.apiKey,
                    canSubmit = s.canSubmit,
                    isSaving = false,
                )

                is OnboardStateViewModel.Saving -> OnboardUiState(
                    reason = onboard.reason,
                    apiKey = "",
                    canSubmit = false,
                    isSaving = true,
                )
            }
        }
        .stateInWhileSubscribed(
            scope = viewModelScope,
            initialValue = initialState,
        )

    fun onApiKeyChanged(text: String) {
        core.update(Event.Onboard(OnboardEvent.ApiKey(text)))
    }

    fun onSubmit() {
        core.update(Event.Onboard(OnboardEvent.Submit))
    }
}
