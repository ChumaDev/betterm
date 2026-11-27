import { createContext, createElement, useContext, type ReactNode } from 'react';
import { api as defaultApi } from './client';
import type { BettermApi } from './types';

const ApiContext = createContext<BettermApi>(defaultApi);

/** Supplies the backend to the tree. Tests pass a mock backend here. */
export function ApiProvider({ value, children }: { value: BettermApi; children?: ReactNode }) {
  return createElement(ApiContext.Provider, { value }, children);
}

export function useApi(): BettermApi {
  return useContext(ApiContext);
}
