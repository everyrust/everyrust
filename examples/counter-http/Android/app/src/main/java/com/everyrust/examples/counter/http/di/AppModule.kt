package com.everyrust.examples.counter.http.di

import com.everyrust.examples.counter.http.core.Core
import com.everyrust.examples.counter.http.core.HttpClient
import com.everyrust.examples.counter.http.core.SseClient
import org.koin.core.module.dsl.singleOf
import org.koin.dsl.module

val appModule = module {
    singleOf(::HttpClient)
    singleOf(::SseClient)
    singleOf(::Core)
}
