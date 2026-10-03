import { createSlice, type PayloadAction } from "@reduxjs/toolkit";

export type LocalPersistenceOperation = "read" | "write" | "remove";
export type LocalPersistenceStatus = "pending" | "succeeded" | "failed";

export interface LocalPersistenceRecord {
  attemptId: number;
  operation: LocalPersistenceOperation;
  status: LocalPersistenceStatus;
  error: string | null;
}

export interface LocalPersistenceState {
  byKey: Record<string, LocalPersistenceRecord>;
}

const initialState: LocalPersistenceState = { byKey: {} };

const localPersistenceSlice = createSlice({
  name: "localPersistence",
  initialState,
  reducers: {
    localPersistenceOperationStarted(state, action: PayloadAction<{ key: string; operation: LocalPersistenceOperation }>) {
      const previousAttemptId = state.byKey[action.payload.key]?.attemptId ?? 0;
      state.byKey[action.payload.key] = {
        attemptId: previousAttemptId + 1,
        operation: action.payload.operation,
        status: "pending",
        error: null,
      };
    },
    localPersistenceOperationSucceeded(state, action: PayloadAction<{ key: string; attemptId: number }>) {
      const record = state.byKey[action.payload.key];
      if (!record || record.attemptId !== action.payload.attemptId || record.status !== "pending") return;
      record.status = "succeeded";
      record.error = null;
    },
    localPersistenceOperationFailed(state, action: PayloadAction<{ key: string; attemptId: number; error: string }>) {
      const record = state.byKey[action.payload.key];
      if (!record || record.attemptId !== action.payload.attemptId || record.status !== "pending") return;
      record.status = "failed";
      record.error = action.payload.error.slice(0, 500);
    },
  },
});

export const {
  localPersistenceOperationStarted,
  localPersistenceOperationSucceeded,
  localPersistenceOperationFailed,
} = localPersistenceSlice.actions;

export const localPersistenceReducer = localPersistenceSlice.reducer;

export function selectLocalPersistenceRecord(
  state: { localPersistence: LocalPersistenceState },
  key: string,
): LocalPersistenceRecord | null {
  return state.localPersistence.byKey[key] ?? null;
}
