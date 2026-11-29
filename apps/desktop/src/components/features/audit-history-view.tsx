import { useCallback, useEffect, useState } from "react";
import { api, type AuditEvent } from "@/lib/api";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

export function AuditHistoryView() {
  const [events, setEvents] = useState<AuditEvent[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadEvents = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await api.listAuditEvents(100);
      setEvents(list);
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to load audit history.");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadEvents();
  }, [loadEvents]);

  if (loading) {
    return <LoadingSkeleton rows={5} />;
  }

  return (
    <div className="space-y-4">
      <p className="text-[13px] text-muted-foreground">
        Immutable record of company initialization, postings, reversals, payments, and period locks.
      </p>
      {error && <Alert variant="destructive">{error}</Alert>}
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>Timestamp (UTC)</TableHead>
            <TableHead>Event</TableHead>
            <TableHead>Entity</TableHead>
            <TableHead>Summary</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {events.length === 0 ? (
            <TableRow>
              <TableCell colSpan={4} className="py-8 text-center text-muted-foreground">
                No audit events recorded yet.
              </TableCell>
            </TableRow>
          ) : (
            events.map((ev) => (
              <TableRow key={ev.id}>
                <TableCell className="font-mono text-xs">{ev.createdAt.slice(0, 19)}Z</TableCell>
                <TableCell>
                  <Badge variant="default">{ev.eventType}</Badge>
                </TableCell>
                <TableCell className="capitalize text-muted-foreground">
                  {ev.entityType.replace("_", " ")}
                </TableCell>
                <TableCell>{ev.summary}</TableCell>
              </TableRow>
            ))
          )}
        </TableBody>
      </Table>
    </div>
  );
}
