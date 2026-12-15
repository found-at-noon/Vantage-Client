export type NotificationTone = "info" | "success" | "error";

export interface AppNotification {
  id: number;
  message: string;
  tone: NotificationTone;
  createdAt: number;
  read: boolean;
}
