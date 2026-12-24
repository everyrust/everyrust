package com.everyrust.examples.counter.routing.di

import com.everyrust.examples.counter.routing.core.Core
import com.everyrust.examples.counter.routing.core.HttpClient
import com.everyrust.examples.counter.routing.core.SseClient
import org.koin.core.module.dsl.singleOf
import org.koin.dsl.module

val appModule = module {
    singleOf(::HttpClient)
    singleOf(::SseClient)
    singleOf(::Core)
}
